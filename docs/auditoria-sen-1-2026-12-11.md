# SEN-1 — Auditoria completa do sensor-panel (2026-12-11)

> Tarefa SEN-1 do backlog (seção 2.13). Auditoria somente leitura via API do
> GitHub sobre `main` em `c866d6d` (2026-12-08), conferida em 2026-12-11.
> Nenhum código foi alterado; este relatório é o único arquivo novo.
> Segredos: só existência foi verificada, nenhum valor é reproduzido.

## Resumo executivo

O sensor-panel é mesmo o repo mais acabado do ecossistema: público, MIT,
descrição presente, 0 issues/PRs abertos, CI verde no último push e release
`v0.3.0` publicada com ZIP + SHA256. A contagem declarada de **92 testes
Pester confere exatamente** (71 + 21). Os problemas reais são de processo e
documentação, não de ausência de base:

1. **O workflow de release não instala Pester/PSScriptAnalyzer** — e o
   `Testar.ps1` pula o Pester com apenas um aviso quando ele não está
   instalado. Ou seja: a release pode ser publicada tendo rodado só parser +
   fumaça, sem os 92 testes. É o achado mais importante (afeta SEN-2/SEN-7).
2. **PSScriptAnalyzer nunca reprova** (`Testar.ps1`: "só aviso, não reprova",
   inclusive se o próprio analyzer falhar). O CI já existe e é verde, mas o
   portão de qualidade é mais fraco do que parece (SEN-2 é endurecer, não criar).
3. **Dois READMEs + `ANALISE.md` + `PUBLICAR.md` divergindo**: o
   `README-NOVA-VERSAO.md` (341 linhas) virou changelog/roteiro de teste, o
   `ANALISE.md` descreve o estado pré-0.3.0 ("sem licença, sem testes, sem
   CI") que já não é verdade, e o `PUBLICAR.md` ainda fala da pasta local
   `nova-versao/` "só local, nada no GitHub".
4. **Não há 0.4.0 no GitHub**: `VERSION` = `0.3.0`, tags só `v0.3.0` e
   `v0.1.0-beta`. A divergência hub (0.4.0 instalada no PC) × GitHub continua
   aberta (SEN-16).
5. **Monólitos**: `Painel.ps1` (1.718 linhas) + `Sensors.psm1` (1.293 linhas)
   = 62,7% dos bytes do repo. Serializar edições por arquivo entre contas.

## Inventário (main, c866d6d)

- **22 arquivos, 252.479 bytes, 4.865 linhas** no total; 3 diretórios
  (`.github/`, `.github/workflows/`, `tests/`). Sem binários versionados
  (nenhum `.exe`/`.dll`/`.zip`/imagem), sem `.env`/chaves/credenciais.
- Por extensão: 5 `.md`, 4 `.ps1`, 3 `.json`, 2 `.yml`, 1 `.psm1`, 1 `.cs`,
  1 `.psd1`, 1 `.bat`, 1 `.vbs`, 3 sem extensão (`LICENSE`, `VERSION`,
  `.gitignore`).
- Repo: público, linguagem PowerShell, licença MIT, tamanho 150 KB (GitHub),
  último push 2026-12-08, 0 issues/PRs abertos, nenhum PR na história
  (lista `state=all` vazia), topics vazios, descrição sem acentos (SEN-15).
- Branches (4): `main`, `feat/sensor-panel-v2`,
  `backup/chat-checkpoint-2026-10-28`, `backup/local-worktree-2026-10-28`
  — as três últimas paradas desde outubro, sem PR; decidir arquivar/apagar
  (não feito aqui: nada destrutivo).

| Arquivo | Bytes | Linhas | Papel |
|---|---:|---:|---|
| `Painel.ps1` | 94.199 | 1.718 | UI WinForms, 32 funções |
| `Sensors.psm1` | 64.101 | 1.293 | Leitores/lógica, 38 funções |
| `README-NOVA-VERSAO.md` | 24.387 | 341 | Changelog + roteiros de teste |
| `tests/Sensors.Tests.ps1` | 20.162 | 465 | 71 testes Pester |
| `Sensors.cs` | 14.677 | 306 | Interop C# (7 classes) |
| `ANALISE.md` | 7.502 | 96 | Análise pré-0.3.0 (desatualizada) |
| `Testar.ps1` | 6.600 | 140 | Parser + fumaça + Pester + analyzer |
| `PUBLICAR.md` | 4.546 | 116 | Checklist manual de release |
| `tests/Smoke.Tests.ps1` | 4.337 | 93 | 21 testes de fumaça |
| `README.md` | 3.596 | 74 | README atual da 0.3.0 |
| `PSScriptAnalyzerSettings.psd1` | 1.653 | 45 | 8 regras (Error+Warning) |
| `Atualizar.bat` | 1.560 | 44 | Fecha painel antigo, abre o novo |
| `.github/workflows/release.yml` | 1.149 | 41 | Tag `v*` → ZIP+SHA256+release |
| `.github/workflows/ci.yml` | 538 | 24 | Push/PR na main → `Testar.ps1` |
| `LICENSE` | 1.063 | 21 | MIT |
| `AGENT_PROGRESS_NOTICE.md` | 863 | 16 | Ponteiro p/ hub de coordenação |
| `AbrirPainel.vbs` | 570 | 12 | Launcher sem janela de console |
| `config.json` | 533 | 1 | Configuração (JSON em 1 linha) |
| `xiri.json` | 384 | 11 | Contrato com o xiri-launcher |
| `.gitignore` | 51 | 6 | `*.log *.tmp *.bak dist/ sessoes.json recordes.json` |
| `VERSION` | 6 | 1 | `0.3.0` |
| `profiles.json` | 2 | 1 | `[]` (lista vazia) |

Código de produção (`Painel.ps1`+`Sensors.psm1`+`Sensors.cs`+`Testar.ps1`):
3.457 linhas. Testes: 558 linhas. Documentação `.md`: 643 linhas.

## Monólitos

- `Painel.ps1`: 32 funções misturando tema/formatação, cards/sparklines,
  formulários (configuração, detalhes, ajuda, última sessão), servidor web
  local e leitura em background. Qualquer tarefa de UI toca este arquivo:
  **uma conta por vez** (SEN-10/SEN-11 já preveem extrações fatiadas).
- `Sensors.psm1`: 38 funções — config, formatação pura, HWiNFO/WMI, rede,
  ping, disco, bateria, perfis de jogo, sessões/recordes. É o módulo testado;
  boa parte é função pura (testável sem hardware).
- `Sensors.cs`: 306 linhas, 7 classes de interop; o smoke test garante que o
  módulo compila este arquivo em vez de C# embutido. Auditoria de P/Invoke/WMI
  continua sendo a SEN-13.
- Sem `TODO`/`FIXME` no `Painel.ps1`/`Sensors.cs`; 2 ocorrências no
  `Sensors.psm1`. Nenhuma linha com palavra-chave de segredo
  (password/token/secret/api-key) nos três arquivos de código; a única
  ocorrência no repo é a regra do `AGENT_PROGRESS_NOTICE.md` proibindo
  segredos no hub. Nenhum caminho absoluto de disco fixo nos monólitos
  (o smoke test também proíbe nome de hardware fixo: `5600X`/`7800`).

## Testes Pester (contagem real)

**92 testes no total — confere com o declarado** no `README.md` e no
`PUBLICAR.md` ("92 testes passando no PC").

| Arquivo | `Describe` | `It` | Skip/Tag |
|---|---:|---:|---|
| `tests/Sensors.Tests.ps1` | 22 | 71 | nenhum |
| `tests/Smoke.Tests.ps1` | 4 | 21 | nenhum |

- Cobertura do módulo: config (padrões, inválido, limites, salvar/relê),
  temperatura, formatação (clock, sparkline, FPS, GB), rede, HWiNFO
  (ventoinha/potência/hotspot/SSD/núcleos), temas, gargalo, tendência,
  ping médio, top GPU, CPU%, resumo, sessões, recordes e perfis de jogo.
- Smoke: arquivos obrigatórios, sintaxe, BOM UTF-8 nos 4 scripts, paleta de
  cores consistente, sem `catch {}` vazio, sem hardware fixo, sem `.exe`.
- **Dependentes de Windows/hardware sem etiqueta**: o último `Describe`
  ("Leituras que dependem do Windows") tem 4 testes que chamam
  `Get-DiskStats`, `Get-BatteryInfo`, `Get-PingStats` e
  `Get-TopGpuProcessName` de verdade, só exigindo "não quebra". Não há
  `-Tag`/`-Skip` em nenhum teste — é exatamente a SEN-5 (etiquetar
  unitário × integração).
- `Testar.ps1` roda parser (3 arquivos) + fumaça própria + Pester (se
  instalado; compatível com Pester 4 e 5+) + PSScriptAnalyzer (se instalado,
  só aviso). **Se o Pester não estiver instalado, ele avisa e sai com
  sucesso** — comportamento pensado para o PC do Marcio, perigoso no CI/release.

## CI e release

Workflows ativos: `CI` e `Release`, ambos `windows-latest`, `actions/checkout@v4`.

- `ci.yml` (push/PR na `main`): instala Pester + PSScriptAnalyzer do
  PSGallery (sem fixar versão) e roda `.\Testar.ps1`. Última execução:
  **sucesso em 2026-12-08** (run 48117126230, commit do `ANALISE.md`).
  Histórico: 2 falhas em 2026-12-07 durante a publicação da 0.3.0, depois
  6 sucessos seguidos. CI está verde e é real — SEN-2 vira "endurecer"
  (analyzer reprovando, versões fixadas, falha proposital detectada).
- `release.yml` (tag `v*`, `permissions: contents: write`): roda
  `.\Testar.ps1` **sem instalar Pester/PSScriptAnalyzer** → Pester pulado com
  aviso, release publicada só com parser+fumaça. Depois gera
  `sensor-panel-<VERSION>-windows.zip` com 12 arquivos fixos + `.sha256` e
  publica via `softprops/action-gh-release@v2` com notas automáticas.
  A run da `v0.3.0` (2026-12-07) foi sucesso — mas sem os 92 testes.
- Releases: `v0.3.0` (2026-12-07, ZIP 59.360 B + sha256) e `v0.1.0-beta`
  (2026-10-22, ZIP + `SHA256SUMS.txt`). Tags: só essas duas. **Nenhuma
  0.4.0** — divergência com o hub continua (SEN-16).

### Release ainda é manual (PUBLICAR.md)

O checklist de 116 linhas descreve o processo real: testar no Windows,
copiar a pasta local `nova-versao/` por cima do repo, `git add .`/commit/push,
criar e empurrar a tag, conferir a release e baixar o ZIP para testar
instalação limpa. Riscos registrados:

- Publicação arquivo a arquivo pela web em 2026-12-07 (commits de deleção de
  `SensorPanel.exe`, `SensorPanel.ps1`, `MinhaVersao/*`) mostra o processo
  manual em ação; o `PUBLICAR.md` ainda diz que o código da 0.3.0 está
  "só local, nada no GitHub", o que já não é verdade.
- Plano B do checklist manda apagar e recriar a tag se a release falhar —
  destrutivo e desnecessário se o workflow for corrigido (SEN-7).
- O ZIP leva `config.json` e `profiles.json` (`[]`): quem extrai por cima
  perde configuração e perfis. O `Atualizar.bat` **não copia nada** — fecha o
  painel antigo (inclusive `SensorPanel.exe` legado), confere 5 arquivos na
  pasta nova e abre o painel de lá; ou seja, atualizar = trocar de pasta,
  sem migração de `config.json`/`profiles.json`/`sessoes.json`/`recordes.json`
  e sem rollback (SEN-6/SEN-8).
- O ZIP não leva `README.md` (leva o `README-NOVA-VERSAO.md`), nem
  `xiri.json`, testes ou workflows — coerente para usuário final, mas o
  `xiri.json` aponta para o asset `sensor-panel-0.3.0-windows.zip` fixo:
  a cada release ele precisa ser atualizado à mão (SEN-12).

## READMEs duplicados e documentação

- `README.md` (74 linhas): atual, da 0.3.0, com uso, o que mostra, estado,
  mudanças recentes e limitações. Sem screenshot/GIF (SEN-4).
- `README-NOVA-VERSAO.md` (341 linhas): histórico 0.2.0/0.3.0, decisões de
  unificação, roteiros "Como testar" e changelog por fases. Nenhuma linha
  longa idêntica ao `README.md` — não é cópia, é um segundo documento com
  papel diferente e nome que envelheceu ("nova versão" já é a versão atual).
  Unificação continua sendo a SEN-3, preservando o conteúdo histórico.
- `ANALISE.md` (96 linhas, 07/12): diagnóstico que motivou a 0.3.0, mas
  afirma "sem licença, sem testes, sem CI" e cita arquivos que não existem
  mais (`SensorPanel.ps1`, `MinhaVersao/`). Como foi commitado depois da
  0.3.0 (08/12), hoje induz agente novo a erro; marcar como histórico ou
  arquivar em `docs/` (junto da SEN-3).
- `PUBLICAR.md`: ver seção de release; atualizar na SEN-7.
- Não há `CHANGELOG.md` (SEN-14): o changelog vive dentro do
  `README-NOVA-VERSAO.md`.

## Configuração e contratos

- `VERSION`: `0.3.0` — bate com README, tag, release e smoke test
  (`VERSION é 0.3.0` é um dos 21 testes; subir a versão exige tocar o teste).
- `config.json` (1 linha, JSON válido): `cores` (12 chaves), `tema: Escuro`,
  `letrasGrandes: false`, intervalos 1000/2000 ms com adaptável ligado,
  histórico de FPS 30 s, `monitor` 1280×400 preferindo secundário (nome
  vazio), `temperatura` aviso 70 / crítico 85, `servidorWeb` **desligado**,
  `escutarRede: false`, porta 8080. Padrões seguros; nenhum segredo.
- `xiri.json` (`schema_version: 1`): `visible: true`, título "Sensor Panel",
  categoria `program`, descrição vazia, `windows.asset` =
  `sensor-panel-0.3.0-windows.zip`, entry `powershell` → `Painel.ps1`.
  Contrato ainda sem schema validável documentado (SEN-12).
- `profiles.json`: `[]` — versionado e dentro do ZIP da release; risco de
  sobrescrever perfis do usuário no update (SEN-6).
- `.gitignore` (6 linhas): cobre logs/tmp/bak, `dist/`, `sessoes.json` e
  `recordes.json`; não cobre ZIP/SHA256 gerados à mão nem `Painel.log`
  explicitamente (coberto por `*.log`). Reforço é a SEN-9.

## Achados priorizados (destrava o resto do backlog)

1. **[Alta] Release sem testes**: `release.yml` não instala Pester e o
   `Testar.ps1` pula com aviso. Corrigir junto da SEN-2/SEN-7: instalar
   Pester+analyzer no release e/ou fazer `Testar.ps1` reprovar quando
   chamado em CI (ex.: variável de ambiente `CI`).
2. **[Alta] Analyzer só avisa**: SEN-2 deve fazer o PSScriptAnalyzer reprovar
   (pelo menos `Error`) e fixar versões dos módulos no CI.
3. **[Alta] 0.4.0 não publicada**: divergência hub × GitHub aberta (SEN-16,
   depende de SEN-7/SEN-8).
4. **[Média] Documentação divergente**: dois READMEs, `ANALISE.md` e
   `PUBLICAR.md` desatualizados (SEN-3/SEN-7/SEN-14).
5. **[Média] Testes de hardware sem tag**: 4 testes dependentes de Windows
   sem `-Tag`/`-Skip` (SEN-5).
6. **[Média] Update sem migração**: `Atualizar.bat` não preserva
   config/perfis/sessões; ZIP leva `profiles.json` vazio (SEN-6/SEN-8).
7. **[Baixa] Higiene**: topics vazios e descrição sem acentos (SEN-15),
   `.gitignore` curto (SEN-9), 3 branches paradas de outubro, sem screenshot
   (SEN-4), `config.json` em 1 linha dificulta diff entre contas.

## Próximo passo sugerido

SEN-2 (endurecer CI: analyzer reprovando + versões fixadas) incluindo o
conserto do `release.yml` para instalar o Pester — é pequeno, destrava
SEN-5/SEN-7 e fecha o achado nº 1. Depois SEN-3 (unificar README) e SEN-9.
