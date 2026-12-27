//! Leitura de sensores no Windows via FFI direto (sem crate nova):
//! - GPU AMD: ADL2 PMLog (atiadlxx.dll, vem com o driver; sem driver novo)
//! - VRAM usada: contador de desempenho do Windows (PDH)
//! - CPU/GPU reserva: memoria compartilhada do MSI Afterburner (MAHM) e
//!   do HWiNFO64 (Global\HWiNFO_SENS_SM2), mesmas fontes do painel atual
//! - Temperatura/modelo de disco: IOCTL_STORAGE_QUERY_PROPERTY
//! Fora do Windows, tudo devolve None/erro (o JSON sai com null honesto).

use crate::{
    parse_nvme_health_temperature_c, parse_rtss, parse_temperature_descriptor, RtssApp,
    SharedReading,
};

pub fn debug(msg: &str) {
    if std::env::var_os("SENSOR_CORE_DEBUG").is_some() {
        eprintln!("[debug] {msg}");
    }
}

#[cfg(not(windows))]
mod stub {
    use super::*;
    pub struct Adl;
    impl Adl {
        pub fn init() -> Result<Adl, String> {
            Err("ADL so existe no Windows".into())
        }
        pub fn name(&self) -> &str {
            ""
        }
        pub fn vram_total_bytes(&self) -> Option<u64> {
            None
        }
        pub fn read_pmlog(&self) -> Option<Vec<(bool, i32)>> {
            None
        }
    }
    pub fn pdh_vram_used_bytes() -> Option<u64> {
        None
    }
    pub fn read_afterburner() -> Option<(Vec<SharedReading>, Vec<String>)> {
        None
    }
    pub fn read_hwinfo() -> Option<Vec<SharedReading>> {
        None
    }
    pub fn physical_disk_number(_mount: &str) -> Option<u32> {
        None
    }
    pub fn disk_temperature_c(_n: u32) -> Result<f64, String> {
        Err("IOCTL so existe no Windows".into())
    }
    pub fn disk_model(_n: u32) -> Option<String> {
        None
    }
    pub fn read_rtss() -> Option<Vec<RtssApp>> {
        None
    }
    pub fn ping_ms(_host: &str) -> Option<u32> {
        None
    }
    pub fn tick_ms() -> Option<u32> {
        None
    }
    pub fn idle_segundos() -> Option<u64> {
        None
    }
    /// Fora do Windows: sem leitura global de teclas.
    pub fn tecla_pressionada(_vk: i32) -> bool {
        false
    }
    /// Fora do Windows: sem leitura de controle.
    pub fn iniciar_monitor_controle(_estado: crate::atividade::AtividadeCompartilhada) {}
    /// Fora do Windows: data UTC (so para testes/CLI).
    pub fn local_date() -> (i64, u32, u32) {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        crate::energia::civil_from_days(secs.div_euclid(86_400))
    }
}

#[cfg(not(windows))]
pub use stub::*;

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::c_void;

    type Handle = *mut c_void;
    const INVALID_HANDLE: isize = -1;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(name: *const u16) -> Handle;
        fn GetProcAddress(module: Handle, name: *const u8) -> *mut c_void;
        fn FreeLibrary(module: Handle) -> i32;
        fn OpenFileMappingW(access: u32, inherit: i32, name: *const u16) -> Handle;
        fn MapViewOfFile(map: Handle, access: u32, off_hi: u32, off_lo: u32, bytes: usize) -> *mut c_void;
        fn UnmapViewOfFile(base: *const c_void) -> i32;
        fn CloseHandle(h: Handle) -> i32;
        fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            sec: *mut c_void,
            disposition: u32,
            flags: u32,
            template: Handle,
        ) -> Handle;
        fn DeviceIoControl(
            device: Handle,
            code: u32,
            in_buf: *const c_void,
            in_size: u32,
            out_buf: *mut c_void,
            out_size: u32,
            returned: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
        fn GetLastError() -> u32;
        fn GetTickCount64() -> u64;
        fn GetLocalTime(out: *mut u16);
    }

    extern "C" {
        fn malloc(size: usize) -> *mut c_void;
    }

    extern "C" fn adl_alloc(size: usize) -> *mut c_void {
        unsafe { malloc(size) }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    struct Dll(Handle);
    impl Dll {
        fn load(name: &str) -> Option<Dll> {
            let h = unsafe { LoadLibraryW(wide(name).as_ptr()) };
            if h.is_null() {
                debug(&format!("LoadLibrary {name} falhou"));
                None
            } else {
                Some(Dll(h))
            }
        }
        fn proc(&self, name: &str) -> Option<*mut c_void> {
            let cname = std::ffi::CString::new(name).ok()?;
            let p = unsafe { GetProcAddress(self.0, cname.as_ptr() as *const u8) };
            if p.is_null() {
                debug(&format!("GetProcAddress {name} nao encontrado"));
                None
            } else {
                Some(p)
            }
        }
    }
    impl Drop for Dll {
        fn drop(&mut self) {
            unsafe { FreeLibrary(self.0) };
        }
    }

    fn read_u32(b: &[u8], off: usize) -> u32 {
        u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
    }
    fn read_i32(b: &[u8], off: usize) -> i32 {
        read_u32(b, off) as i32
    }
    fn read_cstr(b: &[u8], off: usize, len: usize) -> String {
        let slice = &b[off..off + len];
        let end = slice.iter().position(|&c| c == 0).unwrap_or(len);
        String::from_utf8_lossy(&slice[..end]).trim().to_string()
    }

    // ------------------------------------------------------------------ ADL
    type AdlCreate = unsafe extern "system" fn(
        alloc: extern "C" fn(usize) -> *mut c_void,
        enum_connected: i32,
        context: *mut *mut c_void,
    ) -> i32;
    type AdlDestroy = unsafe extern "system" fn(context: *mut c_void) -> i32;
    type AdlNumAdapters = unsafe extern "system" fn(context: *mut c_void, count: *mut i32) -> i32;
    type AdlAdapterInfo = unsafe extern "system" fn(context: *mut c_void, buf: *mut u8, size: i32) -> i32;
    type AdlPmlog = unsafe extern "system" fn(context: *mut c_void, index: i32, buf: *mut u8) -> i32;
    type AdlMemInfo = unsafe extern "system" fn(context: *mut c_void, index: i32, buf: *mut u8) -> i32;

    const ADAPTER_INFO_SIZE: usize = 1572; // sizeof(ADLAdapterInfo)
    const PMLOG_SIZE: usize = 4 + 256 * 8; // size + sensors[256]{supported,value}

    pub struct Adl {
        _dll: Dll,
        context: *mut c_void,
        destroy: AdlDestroy,
        pmlog: AdlPmlog,
        adapter_index: i32,
        name: String,
        vram_total: Option<u64>,
    }

    impl Adl {
        pub fn init() -> Result<Adl, String> {
            let dll = Dll::load("atiadlxx.dll").ok_or("atiadlxx.dll nao encontrada (driver AMD)")?;
            let create: AdlCreate = unsafe {
                std::mem::transmute(dll.proc("ADL2_Main_Control_Create").ok_or("ADL2_Main_Control_Create ausente")?)
            };
            let destroy: AdlDestroy = unsafe {
                std::mem::transmute(dll.proc("ADL2_Main_Control_Destroy").ok_or("ADL2_Main_Control_Destroy ausente")?)
            };
            let num: AdlNumAdapters = unsafe {
                std::mem::transmute(dll.proc("ADL2_Adapter_NumberOfAdapters_Get").ok_or("NumberOfAdapters ausente")?)
            };
            let info: AdlAdapterInfo = unsafe {
                std::mem::transmute(dll.proc("ADL2_Adapter_AdapterInfo_Get").ok_or("AdapterInfo_Get ausente")?)
            };
            let pmlog: AdlPmlog = unsafe {
                std::mem::transmute(dll.proc("ADL2_New_QueryPMLogData_Get").ok_or("QueryPMLogData ausente")?)
            };
            let meminfo: Option<AdlMemInfo> = dll
                .proc("ADL2_Adapter_MemoryInfoX4_Get")
                .map(|p| unsafe { std::mem::transmute(p) });

            let mut context: *mut c_void = std::ptr::null_mut();
            let rc = unsafe { create(adl_alloc, 1, &mut context) };
            debug(&format!("ADL2_Main_Control_Create rc={rc}"));
            if rc != 0 || context.is_null() {
                return Err(format!("ADL2_Main_Control_Create retornou {rc}"));
            }
            let mut count: i32 = 0;
            let rc = unsafe { num(context, &mut count) };
            debug(&format!("NumberOfAdapters rc={rc} count={count}"));
            if rc != 0 || count <= 0 || count > 64 {
                unsafe { destroy(context) };
                return Err(format!("ADL sem adaptadores (rc={rc}, count={count})"));
            }
            let mut buf = vec![0u8; count as usize * ADAPTER_INFO_SIZE];
            let rc = unsafe { info(context, buf.as_mut_ptr(), buf.len() as i32) };
            if rc != 0 {
                unsafe { destroy(context) };
                return Err(format!("AdapterInfo_Get retornou {rc}"));
            }
            // Escolhe o adaptador AMD presente que responde ao PMLog.
            let mut chosen: Option<(i32, String)> = None;
            for i in 0..count as usize {
                let base = i * ADAPTER_INFO_SIZE;
                let index = read_i32(&buf, base + 4);
                let vendor = read_i32(&buf, base + 276);
                let name = read_cstr(&buf, base + 280, 256);
                let present = read_i32(&buf, base + 792);
                debug(&format!("adapter {i}: index={index} vendor=0x{vendor:x} present={present} name={name}"));
                // ADL devolve o vendor como 1002 (decimal), nao 0x1002.
                // iPresent vem 0 na sessao 0 (SSH); quem decide e o PMLog.
                if vendor != 1002 {
                    continue;
                }
                let _ = present;
                let mut pm = vec![0u8; PMLOG_SIZE];
                pm[0..4].copy_from_slice(&(PMLOG_SIZE as i32).to_le_bytes());
                let rc = unsafe { pmlog(context, index, pm.as_mut_ptr()) };
                debug(&format!("QueryPMLogData index={index} rc={rc}"));
                if rc == 0 {
                    chosen = Some((index, name));
                    break;
                }
            }
            let (adapter_index, name) = match chosen {
                Some(c) => c,
                None => {
                    unsafe { destroy(context) };
                    return Err("nenhum adaptador AMD respondeu ao PMLog".into());
                }
            };
            let mut vram_total = None;
            if let Some(meminfo) = meminfo {
                let mut mb = vec![0u8; 512];
                let rc = unsafe { meminfo(context, adapter_index, mb.as_mut_ptr()) };
                let size_mb = i64::from_le_bytes(mb[0..8].try_into().unwrap());
                debug(&format!("MemoryInfoX4 rc={rc} iMemorySize={size_mb}"));
                // Neste driver o campo ja vem em bytes (17163091968 na
                // RX 7800 XT); drivers antigos devolvem MB. Aceita os dois.
                if rc == 0 && size_mb > 1_000_000 {
                    vram_total = Some(size_mb as u64);
                } else if rc == 0 && (1024..=131072).contains(&size_mb) {
                    vram_total = Some(size_mb as u64 * 1024 * 1024);
                }
            }
            Ok(Adl {
                _dll: dll,
                context,
                destroy,
                pmlog,
                adapter_index,
                name,
                vram_total,
            })
        }

        pub fn name(&self) -> &str {
            &self.name
        }
        pub fn vram_total_bytes(&self) -> Option<u64> {
            self.vram_total
        }
        pub fn read_pmlog(&self) -> Option<Vec<(bool, i32)>> {
            let mut pm = vec![0u8; PMLOG_SIZE];
            pm[0..4].copy_from_slice(&(PMLOG_SIZE as i32).to_le_bytes());
            let rc = unsafe { (self.pmlog)(self.context, self.adapter_index, pm.as_mut_ptr()) };
            if rc != 0 {
                debug(&format!("QueryPMLogData rc={rc}"));
                return None;
            }
            let mut out = Vec::with_capacity(256);
            for i in 0..256 {
                let off = 4 + i * 8;
                out.push((read_i32(&pm, off) != 0, read_i32(&pm, off + 4)));
            }
            if std::env::var_os("SENSOR_CORE_DEBUG").is_some() {
                let sup: Vec<String> = out
                    .iter()
                    .enumerate()
                    .filter(|(_, (s, _))| *s)
                    .map(|(i, (_, v))| format!("{i}={v}"))
                    .collect();
                debug(&format!("PMLog suportados: {}", sup.join(" ")));
            }
            Some(out)
        }
    }
    impl Drop for Adl {
        fn drop(&mut self) {
            unsafe { (self.destroy)(self.context) };
        }
    }

    // ------------------------------------------------------------------ PDH
    type PdhOpen = unsafe extern "system" fn(*const u16, usize, *mut Handle) -> u32;
    type PdhAdd = unsafe extern "system" fn(Handle, *const u16, usize, *mut Handle) -> u32;
    type PdhCollect = unsafe extern "system" fn(Handle) -> u32;
    type PdhArray = unsafe extern "system" fn(Handle, u32, *mut u32, *mut u32, *mut u8) -> u32;
    type PdhClose = unsafe extern "system" fn(Handle) -> u32;

    /// VRAM dedicada em uso (bytes) pelo contador do Windows; pega a
    /// maior instancia (a placa fisica; virtuais ficam perto de zero).
    pub fn pdh_vram_used_bytes() -> Option<u64> {
        let dll = Dll::load("pdh.dll")?;
        let open: PdhOpen = unsafe { std::mem::transmute(dll.proc("PdhOpenQueryW")?) };
        let add: PdhAdd = unsafe { std::mem::transmute(dll.proc("PdhAddEnglishCounterW")?) };
        let collect: PdhCollect = unsafe { std::mem::transmute(dll.proc("PdhCollectQueryData")?) };
        let array: PdhArray = unsafe { std::mem::transmute(dll.proc("PdhGetFormattedCounterArrayW")?) };
        let close: PdhClose = unsafe { std::mem::transmute(dll.proc("PdhCloseQuery")?) };
        let mut query: Handle = std::ptr::null_mut();
        let mut counter: Handle = std::ptr::null_mut();
        let result = (|| -> Option<u64> {
            if unsafe { open(std::ptr::null(), 0, &mut query) } != 0 {
                return None;
            }
            let path = wide("\\GPU Adapter Memory(*)\\Dedicated Usage");
            if unsafe { add(query, path.as_ptr(), 0, &mut counter) } != 0 {
                return None;
            }
            if unsafe { collect(query) } != 0 {
                return None;
            }
            const PDH_FMT_LARGE: u32 = 0x0000_0400;
            let mut buf_size: u32 = 0;
            let mut count: u32 = 0;
            let rc = unsafe { array(counter, PDH_FMT_LARGE, &mut buf_size, &mut count, std::ptr::null_mut()) };
            debug(&format!("PDH array sizing rc=0x{rc:x} size={buf_size} count={count}"));
            if buf_size == 0 || count == 0 || count > 64 {
                return None;
            }
            let mut buf = vec![0u8; buf_size as usize];
            let rc = unsafe { array(counter, PDH_FMT_LARGE, &mut buf_size, &mut count, buf.as_mut_ptr()) };
            if rc != 0 {
                debug(&format!("PDH array rc=0x{rc:x}"));
                return None;
            }
            // PDH_FMT_COUNTERVALUE_ITEM_W: szName ptr, CStatus u32, pad, i64.
            let mut best: i64 = 0;
            for i in 0..count as usize {
                let off = i * 24;
                if off + 24 > buf.len() {
                    break;
                }
                let status = read_u32(&buf, off + 8);
                let value = i64::from_le_bytes(buf[off + 16..off + 24].try_into().unwrap());
                debug(&format!("PDH instancia {i}: status=0x{status:x} dedicated={value}"));
                if status == 0 && value > best {
                    best = value;
                }
            }
            if best > 0 {
                Some(best as u64)
            } else {
                None
            }
        })();
        if !query.is_null() {
            unsafe { close(query) };
        }
        result
    }

    // ------------------------------------------------- memoria compartilhada
    const FILE_MAP_READ: u32 = 0x0004;

    /// Copia o mapa de memoria: le o cabecalho, calcula o tamanho total
    /// com a closure e copia so o necessario (com teto de seguranca).
    fn read_shared_map(name: &str, total_size: impl Fn(&[u8]) -> Option<usize>) -> Option<Vec<u8>> {
        let map = unsafe { OpenFileMappingW(FILE_MAP_READ, 0, wide(name).as_ptr()) };
        if map.is_null() {
            debug(&format!("OpenFileMapping {name} falhou (fonte fechada?)"));
            return None;
        }
        let view = unsafe { MapViewOfFile(map, FILE_MAP_READ, 0, 0, 0) };
        if view.is_null() {
            unsafe { CloseHandle(map) };
            return None;
        }
        let header = unsafe { std::slice::from_raw_parts(view as *const u8, 64) }.to_vec();
        let total = total_size(&header).filter(|&t| t >= 64 && t <= 16 * 1024 * 1024);
        let data = total.map(|t| unsafe { std::slice::from_raw_parts(view as *const u8, t) }.to_vec());
        unsafe {
            UnmapViewOfFile(view);
            CloseHandle(map);
        }
        data
    }

    /// MSI Afterburner (MAHMSharedMemory), mesmo formato do Sensors.cs.
    /// Nota: o nome nao e Global\, entao so enxerga na mesma sessao do
    /// Windows em que o Afterburner esta aberto (sessao do usuario).
    pub fn read_afterburner() -> Option<(Vec<SharedReading>, Vec<String>)> {
        let data = read_shared_map("MAHMSharedMemory", |h| {
            if read_u32(h, 0) != 0x4D41_484D {
                return None;
            }
            let header = read_u32(h, 8) as usize;
            let count = read_u32(h, 12) as usize;
            let entry = read_u32(h, 16) as usize;
            let gpus = read_u32(h, 24) as usize;
            let gpu_entry = read_u32(h, 28) as usize;
            if count > 4096 || gpus > 64 || entry != 1324 || gpu_entry != 1304 {
                return None;
            }
            Some(header + count * entry + gpus * gpu_entry)
        })?;
        let header = read_u32(&data, 8) as usize;
        let count = read_u32(&data, 12) as usize;
        let gpus = read_u32(&data, 24) as usize;
        let mut readings = Vec::new();
        for i in 0..count {
            let a = header + i * 1324;
            let value = f32::from_le_bytes(data[a + 1300..a + 1304].try_into().unwrap()) as f64;
            if !value.is_finite() || value.abs() >= 1.0e30 {
                continue;
            }
            readings.push(SharedReading {
                name: read_cstr(&data, a, 260),
                unit: read_cstr(&data, a + 260, 260),
                value,
            });
        }
        let gpu_off = header + count * 1324;
        let mut names = Vec::new();
        for i in 0..gpus {
            let a = gpu_off + i * 1304;
            names.push(read_cstr(&data, a + 520, 260));
        }
        debug(&format!("MAHM: {} leituras, gpus={names:?}", readings.len()));
        if std::env::var_os("SENSOR_CORE_DEBUG").is_some() {
            for r in &readings {
                debug(&format!("MAHM leitura: {} = {} {}", r.name, r.value, r.unit));
            }
        }
        Some((readings, names))
    }

    /// HWiNFO64 (Global\HWiNFO_SENS_SM2), mesmo formato do Sensors.cs.
    pub fn read_hwinfo() -> Option<Vec<SharedReading>> {
        let data = read_shared_map("Global\\HWiNFO_SENS_SM2", |h| {
            if read_u32(h, 0) != 0x5369_5748 {
                return None;
            }
            let sensor_off = read_u32(h, 20) as usize;
            let sensor_size = read_u32(h, 24) as usize;
            let sensor_count = read_u32(h, 28) as usize;
            let reading_off = read_u32(h, 32) as usize;
            let reading_size = read_u32(h, 36) as usize;
            let reading_count = read_u32(h, 40) as usize;
            if sensor_size < 136 || reading_size < 292 || sensor_count > 100_000 || reading_count > 100_000 {
                return None;
            }
            Some(
                (sensor_off + sensor_count * sensor_size)
                    .max(reading_off + reading_count * reading_size),
            )
        })?;
        let reading_off = read_u32(&data, 32) as usize;
        let reading_size = read_u32(&data, 36) as usize;
        let reading_count = read_u32(&data, 40) as usize;
        let mut readings = Vec::new();
        for i in 0..reading_count {
            let a = reading_off + i * reading_size;
            if a + 292 > data.len() {
                break;
            }
            let value = f64::from_le_bytes(data[a + 284..a + 292].try_into().unwrap());
            if !value.is_finite() {
                continue;
            }
            readings.push(SharedReading {
                name: read_cstr(&data, a + 12, 128),
                unit: read_cstr(&data, a + 268, 16),
                value,
            });
        }
        debug(&format!("HWiNFO: {} leituras", readings.len()));
        Some(readings)
    }

    // ---------------------------------------------------------------- discos
    const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002D_1400;
    const IOCTL_STORAGE_GET_DEVICE_NUMBER: u32 = 0x002D_1080;

    fn open_device(path: &str) -> Option<Handle> {
        // Acesso 0 (FILE_ANY_ACCESS): nao pede admin nem trava o volume.
        let h = unsafe {
            CreateFileW(
                wide(path).as_ptr(),
                0,
                0x0000_0001 | 0x0000_0002, // share read/write
                std::ptr::null_mut(),
                3, // OPEN_EXISTING
                0,
                std::ptr::null_mut(),
            )
        };
        if h as isize == INVALID_HANDLE || h.is_null() {
            debug(&format!("CreateFile {path} erro {}", unsafe { GetLastError() }));
            None
        } else {
            Some(h)
        }
    }

    fn ioctl(h: Handle, code: u32, input: &[u8], out_size: usize) -> Result<Vec<u8>, u32> {
        let mut out = vec![0u8; out_size];
        let mut returned: u32 = 0;
        let ok = unsafe {
            DeviceIoControl(
                h,
                code,
                input.as_ptr() as *const c_void,
                input.len() as u32,
                out.as_mut_ptr() as *mut c_void,
                out_size as u32,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            Err(unsafe { GetLastError() })
        } else {
            out.truncate(returned as usize);
            Ok(out)
        }
    }

    /// Numero do disco fisico de um volume ("C:\\" -> PhysicalDriveN).
    pub fn physical_disk_number(mount: &str) -> Option<u32> {
        let letter = mount.chars().next()?;
        if !letter.is_ascii_alphabetic() {
            return None;
        }
        let h = open_device(&format!("\\\\.\\{letter}:"))?;
        let r = ioctl(h, IOCTL_STORAGE_GET_DEVICE_NUMBER, &[], 12);
        unsafe { CloseHandle(h) };
        let data = r.ok()?;
        if data.len() < 12 {
            return None;
        }
        Some(read_u32(&data, 4))
    }

    fn query_property(n: u32, property_id: u32) -> Result<Vec<u8>, String> {
        let h = open_device(&format!("\\\\.\\PhysicalDrive{n}"))
            .ok_or_else(|| format!("nao abriu PhysicalDrive{n}"))?;
        let mut input = [0u8; 12];
        input[0..4].copy_from_slice(&property_id.to_le_bytes());
        let r = ioctl(h, IOCTL_STORAGE_QUERY_PROPERTY, &input, 1024);
        unsafe { CloseHandle(h) };
        r.map_err(|e| format!("IOCTL propriedade {property_id} erro {e}"))
    }

    /// Temperatura do disco fisico (StorageDeviceTemperatureProperty=52).
    /// Se o descritor nao responde (caso do disco E:), tenta o log
    /// de saude NVMe pela propriedade de protocolo (1.3.0 item 7),
    /// ainda sem admin (acesso 0). Disco SATA sem descritor continua
    /// sem leitura: ai a tela mostra "--" e o aviso pode ser
    /// silenciado nas Configuracoes.
    pub fn disk_temperature_c(n: u32) -> Result<f64, String> {
        let descritor = match query_property(n, 52) {
            Ok(d) => parse_temperature_descriptor(&d),
            Err(e52) => {
                debug(&format!("PhysicalDrive{n} propriedade 52: {e52}; tentando 51"));
                match query_property(n, 51) {
                    Ok(d) => parse_temperature_descriptor(&d),
                    Err(e51) => {
                        debug(&format!("PhysicalDrive{n} propriedade 51: {e51}"));
                        None
                    }
                }
            }
        };
        if let Some(t) = descritor {
            return Ok(t);
        }
        nvme_health_temperature_c(n)
            .ok_or_else(|| "descritor e log NVMe sem temperatura valida".to_string())
    }

    /// Log de saude NVMe (SMART/Health, pagina 0x02) via
    /// StorageDeviceProtocolSpecificProperty=50, sem admin.
    /// Layout: STORAGE_PROPERTY_QUERY (PropertyId, QueryType) +
    /// STORAGE_PROTOCOL_SPECIFIC_DATA (10 u32) em AdditionalParameters;
    /// ProtocolDataOffset e relativo ao inicio dessa estrutura.
    fn nvme_health_temperature_c(n: u32) -> Option<f64> {
        let h = open_device(&format!("\\\\.\\PhysicalDrive{n}"))?;
        // Cabecalho 8 + estrutura de protocolo 40 + log 512.
        let mut input = vec![0u8; 8 + 40 + 512];
        let put = |buf: &mut [u8], off: usize, v: u32| {
            buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
        };
        put(&mut input, 0, 50); // StorageDeviceProtocolSpecificProperty
        put(&mut input, 4, 0); // PropertyStandardQuery
        put(&mut input, 8, 3); // ProtocolTypeNvme
        put(&mut input, 12, 2); // NVMeDataTypeLogPage
        put(&mut input, 16, 0x02); // pagina SMART/Health Information
        put(&mut input, 20, 0); // subvalor
        put(&mut input, 24, 40); // ProtocolDataOffset (apos a estrutura)
        put(&mut input, 28, 512); // ProtocolDataLength
        let r = ioctl(h, IOCTL_STORAGE_QUERY_PROPERTY, &input, 8 + 40 + 512);
        unsafe { CloseHandle(h) };
        let data = r
            .map_err(|e| debug(&format!("PhysicalDrive{n} log NVMe erro {e}")))
            .ok()?;
        // Saida: mesmo cabecalho; o log comeca em 8 + ProtocolDataOffset.
        let offset = 8 + read_u32(&data, 8 + 16) as usize;
        let log = data.get(offset..offset + 512).or_else(|| data.get(48..))?;
        let t = parse_nvme_health_temperature_c(log);
        debug(&format!("PhysicalDrive{n} log NVMe: temperatura {t:?}"));
        t
    }

    /// Modelo do disco fisico (StorageDeviceProperty=0).
    pub fn disk_model(n: u32) -> Option<String> {
        let data = query_property(n, 0).ok()?;
        if data.len() < 36 {
            return None;
        }
        let vendor_off = read_u32(&data, 12) as usize;
        let product_off = read_u32(&data, 16) as usize;
        let part = |off: usize| -> String {
            if off == 0 || off >= data.len() {
                String::new()
            } else {
                read_cstr(&data, off, data.len() - off)
            }
        };
        let model = format!("{} {}", part(vendor_off), part(product_off))
            .trim()
            .to_string();
        if model.is_empty() {
            None
        } else {
            Some(model)
        }
    }

    // ------------------------------------------------------------------ RTSS
    /// Apps capturados pelo RTSS, mesma fonte do painel atual.
    /// None = RTSS fechado; lista vazia = aberto sem jogo capturado.
    /// Neste PC (25/12/2026) o mapa e local da sessao
    /// ("RTSSSharedMemoryV2" sem prefixo; o Global\ do Sensors.cs nao
    /// existe e o painel atual tambem nao enxerga). Tenta os dois.
    pub fn read_rtss() -> Option<Vec<RtssApp>> {
        let ler = |nome: &str| read_shared_map(nome, |h| {
            if !matches!(read_u32(h, 0), 0x5254_5353 | 0x5353_5452) {
                return None;
            }
            let entry = read_u32(h, 8) as usize;
            let offset = read_u32(h, 12) as usize;
            let count = read_u32(h, 16) as usize;
            if entry == 0 || count > 256 {
                return None;
            }
            offset.checked_add(count.checked_mul(entry)?)
        });
        let data = ler("RTSSSharedMemoryV2").or_else(|| ler("Global\\RTSSSharedMemoryV2"))?;
        parse_rtss(&data)
    }

    // ------------------------------------------------------------------ ping
    #[link(name = "iphlpapi")]
    extern "system" {
        fn IcmpCreateFile() -> Handle;
        fn IcmpSendEcho(
            handle: Handle,
            dest: u32,
            data: *const c_void,
            size: u16,
            options: *mut c_void,
            reply: *mut c_void,
            reply_size: u32,
            timeout_ms: u32,
        ) -> u32;
        fn IcmpCloseHandle(handle: Handle) -> i32;
    }

    /// Ping ICMP de verdade (IcmpSendEcho, sem admin), como o
    /// System.Net.NetworkInformation.Ping do painel atual.
    /// Host pode ser IP ou nome (resolve pelo DNS do sistema).
    pub fn ping_ms(host: &str) -> Option<u32> {
        use std::net::ToSocketAddrs;
        let addr = (host, 0u16).to_socket_addrs().ok()?.find(|a| a.is_ipv4())?;
        let octets = match addr.ip() {
            std::net::IpAddr::V4(v4) => v4.octets(),
            _ => return None,
        };
        // IPAddr do Windows: u32 em ordem de rede (primeiro octeto no
        // byte menos significativo em little-endian).
        let dest = u32::from_le_bytes(octets);
        let handle = unsafe { IcmpCreateFile() };
        if handle as isize == INVALID_HANDLE || handle.is_null() {
            return None;
        }
        let payload = [0u8; 32];
        // ICMP_ECHO_REPLY: Address u32, Status u32, RoundTripTime u32, ...
        let mut reply = [0u8; 128];
        let sent = unsafe {
            IcmpSendEcho(
                handle,
                dest,
                payload.as_ptr() as *const c_void,
                payload.len() as u16,
                std::ptr::null_mut(),
                reply.as_mut_ptr() as *mut c_void,
                reply.len() as u32,
                800,
            )
        };
        unsafe { IcmpCloseHandle(handle) };
        if sent == 0 {
            debug(&format!("ping {host}: sem resposta"));
            return None;
        }
        let status = read_u32(&reply, 4);
        if status != 0 {
            debug(&format!("ping {host}: status {status}"));
            return None;
        }
        Some(read_u32(&reply, 8))
    }

    /// Tick do Windows em ms (32 bits baixos, mesmo relogio do
    /// dwTime0/dwTime1 do RTSS): serve para saber se a entrada do
    /// jogo no RTSS esta fresca ou e resto de app que parou.
    pub fn tick_ms() -> Option<u32> {
        Some(unsafe { GetTickCount64() } as u32)
    }

    // ------------------------------------------------------------- idle
    #[link(name = "user32")]
    extern "system" {
        fn GetLastInputInfo(info: *mut LastInputInfo) -> i32;
        fn GetAsyncKeyState(vk: i32) -> i16;
    }

    /// Tecla pressionada agora, no sistema inteiro (1.7.0: atalho
    /// global da espera, sem registrar hotkey nem roubar a tecla
    /// do jogo — so observa a combinacao Ctrl+Alt/Shift+letra).
    pub fn tecla_pressionada(vk: i32) -> bool {
        unsafe { GetAsyncKeyState(vk) as u16 & 0x8000 != 0 }
    }

    #[repr(C)]
    struct LastInputInfo {
        cb_size: u32,
        dw_time: u32,
    }

    /// Segundos desde a ultima interacao (teclado/mouse) na sessao,
    /// via GetLastInputInfo: fonte honesta de idle sem admin
    /// (1.4.0 itens 8/10). dwTime e o tick (32 bits) do ultimo
    /// input; a subtracao com wrap aguenta a virada dos 49 dias.
    /// Falha da API = None (protecao/descanso nao entram no chute).
    pub fn idle_segundos() -> Option<u64> {
        let mut info = LastInputInfo {
            cb_size: std::mem::size_of::<LastInputInfo>() as u32,
            dw_time: 0,
        };
        if unsafe { GetLastInputInfo(&mut info) } == 0 {
            return None;
        }
        let agora = unsafe { GetTickCount64() } as u32;
        Some((agora.wrapping_sub(info.dw_time) / 1000) as u64)
    }

    // ------------------------------------------------- controle (1.6.0)
    // DualSense (PS5) via HID cru (SetupAPI + ReadFile overlapped,
    // sem admin e sem driver novo; USB e Bluetooth) e Xbox via
    // XInput. Thread propria com polling ~8x/s: so o instante da
    // ultima atividade e guardado, nunca qual botao foi apertado.
    #[link(name = "setupapi")]
    extern "system" {
        fn SetupDiGetClassDevsW(
            guid: *const Guid,
            enumerator: *const u16,
            hwnd: Handle,
            flags: u32,
        ) -> Handle;
        fn SetupDiEnumDeviceInterfaces(
            devinfo: Handle,
            devinfo_data: *mut c_void,
            guid: *const Guid,
            index: u32,
            data: *mut SpDeviceInterfaceData,
        ) -> i32;
        fn SetupDiGetDeviceInterfaceDetailW(
            devinfo: Handle,
            data: *mut SpDeviceInterfaceData,
            detail: *mut u8,
            detail_size: u32,
            required: *mut u32,
            devinfo_data: *mut c_void,
        ) -> i32;
        fn SetupDiDestroyDeviceInfoList(devinfo: Handle) -> i32;
    }
    #[link(name = "hid")]
    extern "system" {
        fn HidD_GetHidGuid(guid: *mut Guid);
        fn HidD_GetAttributes(device: Handle, attributes: *mut HiddAttributes) -> i32;
        fn HidD_SetNumInputBuffers(device: Handle, count: u32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn ReadFile(
            file: Handle,
            buf: *mut u8,
            bytes: u32,
            read: *mut u32,
            overlapped: *mut Overlapped,
        ) -> i32;
        fn CreateEventW(
            sec: *mut c_void,
            manual_reset: i32,
            initial: i32,
            name: *const u16,
        ) -> Handle;
        fn ResetEvent(event: Handle) -> i32;
        fn WaitForSingleObject(handle: Handle, ms: u32) -> u32;
        fn GetOverlappedResult(
            file: Handle,
            overlapped: *mut Overlapped,
            transferred: *mut u32,
            wait: i32,
        ) -> i32;
        fn CancelIo(file: Handle) -> i32;
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Guid {
        d1: u32,
        d2: u16,
        d3: u16,
        d4: [u8; 8],
    }
    #[repr(C)]
    struct SpDeviceInterfaceData {
        cb_size: u32,
        guid: Guid,
        flags: u32,
        reserved: usize,
    }
    #[repr(C)]
    #[derive(Default)]
    struct HiddAttributes {
        size: u32,
        vendor_id: u16,
        product_id: u16,
        version: u16,
    }
    #[repr(C)]
    struct Overlapped {
        internal: usize,
        internal_high: usize,
        offset: u32,
        offset_high: u32,
        event: Handle,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct XInputGamepad {
        buttons: u16,
        left_trigger: u8,
        right_trigger: u8,
        thumb_lx: i16,
        thumb_ly: i16,
        thumb_rx: i16,
        thumb_ry: i16,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct XInputState {
        packet: u32,
        gamepad: XInputGamepad,
    }
    type XInputGetState = unsafe extern "system" fn(u32, *mut XInputState) -> u32;

    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const FILE_SHARE_READ: u32 = 1;
    const FILE_SHARE_WRITE: u32 = 2;
    const OPEN_EXISTING: u32 = 3;
    const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
    const ERROR_IO_PENDING: u32 = 997;
    const WAIT_OBJECT_0: u32 = 0;

    /// Procura um DualSense (0CE6) ou DualSense Edge (0DF2) entre
    /// os dispositivos HID e abre o primeiro. None = nao conectado
    /// (ou sem permissao; tenta de novo no proximo ciclo).
    fn abrir_dualsense() -> Option<(Handle, &'static str)> {
        unsafe {
            let mut guid = Guid::default();
            HidD_GetHidGuid(&mut guid);
            let devinfo = SetupDiGetClassDevsW(
                &guid,
                std::ptr::null(),
                std::ptr::null_mut(),
                0x02 | 0x10, // DIGCF_PRESENT | DIGCF_DEVICEINTERFACE
            );
            if devinfo.is_null() || devinfo as isize == INVALID_HANDLE {
                return None;
            }
            let mut achado: Option<(Handle, &'static str)> = None;
            let mut i = 0u32;
            loop {
                let mut data = SpDeviceInterfaceData {
                    cb_size: std::mem::size_of::<SpDeviceInterfaceData>() as u32,
                    guid,
                    flags: 0,
                    reserved: 0,
                };
                if SetupDiEnumDeviceInterfaces(
                    devinfo,
                    std::ptr::null_mut(),
                    &guid,
                    i,
                    &mut data,
                ) == 0
                {
                    break;
                }
                i += 1;
                let mut required = 0u32;
                SetupDiGetDeviceInterfaceDetailW(
                    devinfo,
                    &mut data,
                    std::ptr::null_mut(),
                    0,
                    &mut required,
                    std::ptr::null_mut(),
                );
                if required < 8 {
                    continue;
                }
                let mut buf = vec![0u8; required as usize];
                // cbSize da struct de detalhe: 8 em 64 bits, 6 em 32.
                let cb: u32 = if cfg!(target_pointer_width = "64") { 8 } else { 6 };
                buf[0..4].copy_from_slice(&cb.to_le_bytes());
                if SetupDiGetDeviceInterfaceDetailW(
                    devinfo,
                    &mut data,
                    buf.as_mut_ptr(),
                    required,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                ) == 0
                {
                    continue;
                }
                // Caminho wide comecando no byte 4 da struct.
                let mut path: Vec<u16> = Vec::new();
                let mut off = 4usize;
                while off + 1 < buf.len() {
                    let ch = u16::from_le_bytes([buf[off], buf[off + 1]]);
                    if ch == 0 {
                        break;
                    }
                    path.push(ch);
                    off += 2;
                }
                path.push(0);
                let handle = CreateFileW(
                    path.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    std::ptr::null_mut(),
                    OPEN_EXISTING,
                    FILE_FLAG_OVERLAPPED,
                    std::ptr::null_mut(),
                );
                if handle.is_null() || handle as isize == INVALID_HANDLE {
                    continue;
                }
                let mut attr = HiddAttributes {
                    size: std::mem::size_of::<HiddAttributes>() as u32,
                    ..Default::default()
                };
                let nome = if HidD_GetAttributes(handle, &mut attr) != 0
                    && attr.vendor_id == 0x054C
                {
                    match attr.product_id {
                        0x0CE6 => Some("DualSense (PS5)"),
                        0x0DF2 => Some("DualSense Edge (PS5)"),
                        _ => None,
                    }
                } else {
                    None
                };
                match nome {
                    Some(nome) => {
                        // Fila curta: report velho nao segura o
                        // painel acordado depois que ele solta.
                        HidD_SetNumInputBuffers(handle, 4);
                        achado = Some((handle, nome));
                        break;
                    }
                    None => {
                        CloseHandle(handle);
                    }
                }
            }
            SetupDiDestroyDeviceInfoList(devinfo);
            achado
        }
    }

    /// Le os reports pendentes do DualSense (drena a fila para o
    /// estado ser o de agora, nao o de segundos atras) e marca
    /// atividade se algum mostrar uso. A primeira leitura espera
    /// ate 125 ms; as seguintes so pegam o que ja chegou.
    /// false = dispositivo sumiu/erro (fechar e reenumerar).
    fn drenar_dualsense(handle: Handle, event: Handle) -> Option<bool> {
        let mut ativo = false;
        for rodada in 0..128 {
            let mut buf = [0u8; 78];
            let mut ov = Overlapped {
                internal: 0,
                internal_high: 0,
                offset: 0,
                offset_high: 0,
                event,
            };
            unsafe {
                ResetEvent(event);
                let ok = ReadFile(
                    handle,
                    buf.as_mut_ptr(),
                    buf.len() as u32,
                    std::ptr::null_mut(),
                    &mut ov,
                );
                if ok == 0 {
                    if GetLastError() != ERROR_IO_PENDING {
                        return None;
                    }
                    let espera = if rodada == 0 { 125 } else { 0 };
                    if WaitForSingleObject(event, espera) != WAIT_OBJECT_0 {
                        // Sem report novo: cancela e confirma o
                        // cancelamento antes de reusar o buffer.
                        CancelIo(handle);
                        let mut got = 0u32;
                        GetOverlappedResult(handle, &mut ov, &mut got, 1);
                        break;
                    }
                }
                let mut got = 0u32;
                if GetOverlappedResult(handle, &mut ov, &mut got, 0) == 0 {
                    return None;
                }
                let n = (got as usize).min(buf.len());
                if crate::atividade::dualsense_ativo(&buf[..n]) {
                    ativo = true;
                }
            }
        }
        Some(ativo)
    }

    /// Thread de atividade do controle (1.6.0): DualSense via HID
    /// + Xbox via XInput, polling ~8x/s. Conectar/desconectar sem
    /// travar: erro de leitura fecha o handle e reenumera depois.
    pub fn iniciar_monitor_controle(estado: crate::atividade::AtividadeCompartilhada) {
        std::thread::spawn(move || {
            // XInput e opcional: sem a DLL, so o DualSense conta.
            let xinput_dll = Dll::load("xinput1_4.dll")
                .or_else(|| Dll::load("xinput9_1_0.dll"));
            let xinput_get: Option<XInputGetState> = xinput_dll
                .as_ref()
                .and_then(|d| d.proc("XInputGetState"))
                .map(|p| unsafe { std::mem::transmute(p) });
            let event = unsafe {
                CreateEventW(std::ptr::null_mut(), 1, 0, std::ptr::null())
            };
            let mut dualsense: Option<(Handle, &'static str)> = None;
            let mut ultima_enumeracao: Option<std::time::Instant> = None;
            loop {
                let mut ativo = false;
                let mut xbox_conectado = false;
                if let Some(get_state) = xinput_get {
                    for slot in 0..4u32 {
                        let mut st = XInputState::default();
                        if unsafe { get_state(slot, &mut st) } == 0 {
                            xbox_conectado = true;
                            let g = st.gamepad;
                            if crate::atividade::xinput_ativo(
                                g.buttons,
                                g.thumb_lx,
                                g.thumb_ly,
                                g.thumb_rx,
                                g.thumb_ry,
                                g.left_trigger,
                                g.right_trigger,
                            ) {
                                ativo = true;
                            }
                        }
                    }
                }
                if dualsense.is_none()
                    && ultima_enumeracao
                        .map(|t| t.elapsed() >= std::time::Duration::from_secs(2))
                        .unwrap_or(true)
                {
                    ultima_enumeracao = Some(std::time::Instant::now());
                    dualsense = abrir_dualsense();
                }
                if let Some((handle, _)) = dualsense {
                    match drenar_dualsense(handle, event) {
                        Some(a) => ativo = ativo || a,
                        None => {
                            unsafe { CloseHandle(handle) };
                            dualsense = None;
                            ultima_enumeracao = Some(std::time::Instant::now());
                        }
                    }
                }
                {
                    let mut e = estado.lock().unwrap();
                    e.conectado = dualsense.is_some() || xbox_conectado;
                    e.nome = match dualsense {
                        Some((_, nome)) => Some(nome.to_string()),
                        None if xbox_conectado => {
                            Some("Controle Xbox (XInput)".to_string())
                        }
                        None => None,
                    };
                    if ativo {
                        e.ultima_atividade = Some(std::time::Instant::now());
                    }
                }
                // Com DualSense, a drenagem ja esperou ate 125 ms;
                // sem ele, o sono mantem o polling em ~8x/s.
                if dualsense.is_none() {
                    std::thread::sleep(std::time::Duration::from_millis(125));
                }
            }
        });
    }

    /// Data local (ano, mes, dia) pelo relogio do Windows; a conta
    /// de luz acumula por dia local, nao UTC.
    pub fn local_date() -> (i64, u32, u32) {
        // SYSTEMTIME: ano, mes, diaSemana, dia, hora, min, seg, ms.
        let mut st = [0u16; 8];
        unsafe { GetLocalTime(st.as_mut_ptr()) };
        (st[0] as i64, st[1] as u32, st[3] as u32)
    }
}

#[cfg(windows)]
pub use imp::*;
