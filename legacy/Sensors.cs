// Sensors.cs - leitores de sensores em C# do Sensor Panel.
// Antes este codigo vivia dentro do Sensors.psm1 (Add-Type -TypeDefinition).
// Agora fica num arquivo separado, compilado pelo Add-Type a partir daqui,
// com exatamente os mesmos comportamentos. O painel continua em PowerShell:
// a reescrita completa em WPF e um projeto a parte, nao e este arquivo.
// Fontes: HWiNFO64 (memoria Global\HWiNFO_SENS_SM2), MSI Afterburner
// (MAHMSharedMemory) e RTSS (Global\RTSSSharedMemoryV2).
// Compilado com Add-Type -Path; nao precisa de Visual Studio nem de EXE.

using System;
using System.Collections.Generic;
using System.IO.MemoryMappedFiles;
using System.Text;

public sealed class SensorReading {
    public string Label;
    public string Unit;
    public double Value;
    public uint SensorIndex;
    public uint Type;
}

public sealed class SensorInfo {
    public string Name;
    public uint SensorId;
}

public static class HwinfoReader {
    private const string SharedMemory = "Global\\HWiNFO_SENS_SM2";
    private const uint Signature = 0x53695748;
    // Formato de cada registro, conforme o HWiNFO publica:
    // sensor: id (4) + nome (128 a partir do byte 8) = 136 bytes no mínimo.
    // leitura: tipo (4) + sensor (4) + rótulo (128 a partir do byte 12)
    //          + unidade (16 a partir do byte 268) + valor double (byte 284) = 292 bytes.
    private const uint MinSensorSize = 136;
    private const uint MinReadingSize = 292;
    private const uint MaxCount = 100000;

    public static bool IsRunning() {
        try {
            using (MemoryMappedFile.OpenExisting(SharedMemory)) { }
            return true;
        } catch {
            // Não é erro: só quer dizer que o HWiNFO não está aberto.
            return false;
        }
    }

    public static List<SensorReading> Read(out List<SensorInfo> sensors) {
        sensors = new List<SensorInfo>();
        var readings = new List<SensorReading>();
        try {
            using (var map = MemoryMappedFile.OpenExisting(SharedMemory))
            using (var view = map.CreateViewAccessor(0, 0, MemoryMappedFileAccess.Read)) {
                long capacity = view.Capacity;
                if (capacity < 44)
                    throw new InvalidOperationException("A memória do HWiNFO está menor do que o esperado.");
                if (view.ReadUInt32(0) != Signature)
                    throw new InvalidOperationException("A memória do HWiNFO não tem a assinatura esperada.");
                uint sensorOffset = view.ReadUInt32(20);
                uint sensorSize = view.ReadUInt32(24);
                uint sensorCount = view.ReadUInt32(28);
                uint readingOffset = view.ReadUInt32(32);
                uint readingSize = view.ReadUInt32(36);
                uint readingCount = view.ReadUInt32(40);
                if (sensorSize < MinSensorSize || readingSize < MinReadingSize)
                    throw new InvalidOperationException("O formato do HWiNFO mudou e não é suportado por esta versão.");
                if (sensorCount > MaxCount || readingCount > MaxCount)
                    throw new InvalidOperationException("O HWiNFO informou uma quantidade de sensores impossível.");
                if (sensorOffset < 44 || readingOffset < 44)
                    throw new InvalidOperationException("O formato do HWiNFO mudou e não é suportado por esta versão.");
                if ((long)sensorOffset + (long)sensorCount * sensorSize > capacity ||
                    (long)readingOffset + (long)readingCount * readingSize > capacity)
                    throw new InvalidOperationException("Os dados do HWiNFO passam do fim da memória compartilhada.");
                byte[] text = new byte[128];
                byte[] unit = new byte[16];
                for (uint i = 0; i < sensorCount; i++) {
                    long address = sensorOffset + (long)i * sensorSize;
                    uint id = view.ReadUInt32(address);
                    view.ReadArray(address + 8, text, 0, text.Length);
                    sensors.Add(new SensorInfo {
                        SensorId = id,
                        Name = Encoding.UTF8.GetString(text).TrimEnd('\0')
                    });
                }
                for (uint i = 0; i < readingCount; i++) {
                    long address = readingOffset + (long)i * readingSize;
                    var item = new SensorReading();
                    item.Type = view.ReadUInt32(address);
                    item.SensorIndex = view.ReadUInt32(address + 4);
                    view.ReadArray(address + 12, text, 0, text.Length);
                    item.Label = Encoding.UTF8.GetString(text).TrimEnd('\0');
                    view.ReadArray(address + 268, unit, 0, unit.Length);
                    item.Unit = Encoding.UTF8.GetString(unit).TrimEnd('\0');
                    item.Value = view.ReadDouble(address + 284);
                    readings.Add(item);
                }
            }
        } catch (InvalidOperationException) {
            throw;
        } catch (Exception ex) {
            throw new InvalidOperationException("Não consegui ler o HWiNFO: " + ex.Message, ex);
        }
        return readings;
    }
}

public sealed class AfterburnerReading {
    public string Name;
    public string Unit;
    public float Value;
    public uint GpuIndex;
    public uint SourceId;
}

public sealed class AfterburnerGpu {
    public string Name;
    public string Id;
}

public static class AfterburnerReader {
    private const string SharedMemory = "MAHMSharedMemory";
    private const uint Signature = 0x4D41484D;
    private const uint Version = 0x00020000;
    private const uint MaxEntries = 4096;
    private const uint MaxGpus = 64;
    private const uint EntrySize = 1324;
    private const uint GpuEntrySize = 1304;

    private static string ReadText(MemoryMappedViewAccessor view, long offset, int length) {
        byte[] bytes = new byte[length];
        view.ReadArray(offset, bytes, 0, length);
        int terminator = Array.IndexOf(bytes, (byte)0);
        return Encoding.ASCII.GetString(bytes, 0, terminator < 0 ? bytes.Length : terminator).Trim();
    }

    public static bool IsAvailable() {
        try {
            using (MemoryMappedFile.OpenExisting(SharedMemory, MemoryMappedFileRights.Read)) {
                return true;
            }
        } catch {
            // Não é erro: só quer dizer que o Afterburner não está aberto.
            return false;
        }
    }

    public static List<AfterburnerReading> Read(out List<AfterburnerGpu> gpus) {
        gpus = new List<AfterburnerGpu>();
        var readings = new List<AfterburnerReading>();
        try {
            using (var map = MemoryMappedFile.OpenExisting(SharedMemory, MemoryMappedFileRights.Read))
            using (var view = map.CreateViewAccessor(0, 0, MemoryMappedFileAccess.Read)) {
                if (view.Capacity < 32 || view.ReadUInt32(0) != Signature)
                    throw new InvalidOperationException("A interface do Afterburner não está inicializada. Abra o MSI Afterburner e ative os sensores na aba Monitoring.");
                uint version = view.ReadUInt32(4);
                uint headerSize = view.ReadUInt32(8);
                uint count = view.ReadUInt32(12);
                uint entrySize = view.ReadUInt32(16);
                uint gpuCount = view.ReadUInt32(24);
                uint gpuEntrySize = view.ReadUInt32(28);
                if (version < Version || headerSize < 32 || headerSize > view.Capacity ||
                    count > MaxEntries || gpuCount > MaxGpus ||
                    (count > 0 && entrySize != EntrySize) ||
                    (gpuCount > 0 && gpuEntrySize != GpuEntrySize))
                    throw new InvalidOperationException("O formato do Afterburner mudou e não é suportado por esta versão.");
                long entriesOffset = headerSize;
                long gpuOffset = entriesOffset + (long)count * entrySize;
                long endOffset = gpuOffset + (long)gpuCount * gpuEntrySize;
                if (endOffset > view.Capacity)
                    throw new InvalidOperationException("Os dados do Afterburner estão incompletos.");
                for (uint i = 0; i < count; i++) {
                    long address = entriesOffset + (long)i * entrySize;
                    float value = view.ReadSingle(address + 1300);
                    if (float.IsNaN(value) || float.IsInfinity(value) || Math.Abs(value) >= 1.0e30f)
                        continue;
                    readings.Add(new AfterburnerReading {
                        Name = ReadText(view, address, 260),
                        Unit = ReadText(view, address + 260, 260),
                        Value = value,
                        GpuIndex = view.ReadUInt32(address + 1316),
                        SourceId = view.ReadUInt32(address + 1320)
                    });
                }
                for (uint i = 0; i < gpuCount; i++) {
                    long address = gpuOffset + (long)i * gpuEntrySize;
                    gpus.Add(new AfterburnerGpu {
                        Id = ReadText(view, address, 260),
                        Name = ReadText(view, address + 520, 260)
                    });
                }
            }
        } catch (InvalidOperationException) {
            throw;
        } catch (Exception ex) {
            throw new InvalidOperationException("Não consegui ler o MSI Afterburner: " + ex.Message, ex);
        }
        return readings;
    }
}

public static class RtssReader {
    private const string SharedMemory = "Global\\RTSSSharedMemoryV2";
    private const uint Signature = 0x53535452;

    public static bool IsRunning() {
        try {
            using (MemoryMappedFile.OpenExisting(SharedMemory)) { }
            return true;
        } catch {
            // Não é erro: só quer dizer que o RTSS não está capturando nada.
            return false;
        }
    }

    public static int GetFPS() {
        try {
            using (var map = MemoryMappedFile.OpenExisting(SharedMemory))
            using (var view = map.CreateViewAccessor(0, 0, MemoryMappedFileAccess.Read)) {
                if (view.Capacity < 20 || view.ReadUInt32(0) != Signature) return -1;
                uint appEntrySize = view.ReadUInt32(8);
                uint appArrOffset = view.ReadUInt32(12);
                uint appArrSize = view.ReadUInt32(16);
                if (appEntrySize == 0 || appArrSize == 0 || appArrSize > 256) return -1;
                if ((long)appArrOffset + (long)appArrSize * appEntrySize > view.Capacity) return -1;
                int[,] offsetSets = new int[,] {
                    { 276, 268, 272 },
                    { 532, 524, 528 },
                    { 796, 800, 804 },
                    { 280, 284, 288 },
                };
                int bestFps = -1;
                for (uint i = 0; i < appArrSize; i++) {
                    long b = appArrOffset + (long)i * appEntrySize;
                    uint pid = view.ReadUInt32(b);
                    if (pid == 0) continue;
                    for (int s = 0; s < offsetSets.GetLength(0); s++) {
                        long oFrames = offsetSets[s, 0];
                        long oT0 = offsetSets[s, 1];
                        long oT1 = offsetSets[s, 2];
                        if (oFrames >= appEntrySize || oT1 >= appEntrySize) continue;
                        uint frames = view.ReadUInt32(b + oFrames);
                        uint time0 = view.ReadUInt32(b + oT0);
                        uint time1 = view.ReadUInt32(b + oT1);
                        if (frames > 0 && time1 > time0) {
                            double elapsed = (time1 - time0) / 1000.0;
                            if (elapsed > 0.01) {
                                int fps = (int)Math.Round(frames / elapsed);
                                if (fps > 0 && fps < 5000 && fps > bestFps)
                                    bestFps = fps;
                            }
                        }
                    }
                }
                return bestFps;
            }
        } catch {
            // RTSS ausente ou sem captura: sem FPS, sem erro na tela.
            return -1;
        }
    }

    // Nome do aplicativo que o RTSS esta capturando (ex: "PummelParty.exe").
    // A entrada do app comeca com o PID (4 bytes) e depois o nome (260 bytes,
    // ANSI). Escolhe a entrada com FPS, como o GetFPS faz; sem captura,
    // devolve null e quem chama usa o fallback (processo com mais GPU).
    public static string GetAppName() {
        try {
            using (var map = MemoryMappedFile.OpenExisting(SharedMemory))
            using (var view = map.CreateViewAccessor(0, 0, MemoryMappedFileAccess.Read)) {
                if (view.Capacity < 20 || view.ReadUInt32(0) != Signature) return null;
                uint appEntrySize = view.ReadUInt32(8);
                uint appArrOffset = view.ReadUInt32(12);
                uint appArrSize = view.ReadUInt32(16);
                if (appEntrySize == 0 || appArrSize == 0 || appArrSize > 256) return null;
                if ((long)appArrOffset + (long)appArrSize * appEntrySize > view.Capacity) return null;
                byte[] nameBytes = new byte[260];
                string bestName = null;
                int bestFps = -1;
                for (uint i = 0; i < appArrSize; i++) {
                    long b = appArrOffset + (long)i * appEntrySize;
                    uint pid = view.ReadUInt32(b);
                    if (pid == 0) continue;
                    view.ReadArray(b + 4, nameBytes, 0, nameBytes.Length);
                    string name = Encoding.ASCII.GetString(nameBytes).TrimEnd('\0').Trim();
                    if (string.IsNullOrEmpty(name)) continue;
                    int fps = -1;
                    if (appEntrySize >= 280) {
                        uint frames = view.ReadUInt32(b + 276);
                        uint time0 = view.ReadUInt32(b + 268);
                        uint time1 = view.ReadUInt32(b + 272);
                        if (frames > 0 && time1 > time0) {
                            double elapsed = (time1 - time0) / 1000.0;
                            if (elapsed > 0.01) fps = (int)Math.Round(frames / elapsed);
                        }
                    }
                    if (fps > bestFps) { bestFps = fps; bestName = name; }
                    else if (bestName == null) { bestName = name; }
                }
                return bestName;
            }
        } catch {
            return null;
        }
    }
}
