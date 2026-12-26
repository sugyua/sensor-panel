# Publicação no GitHub — Sensor Panel em Rust

Início: 25/12/2026. Aprovada pelo Marcio ("Publica o Sensor Panel em Rust no GitHub").
Destino: sugyua/sensor-panel (público, MIT).

- [x] 1. Acesso provado (GET /user = sugyua) e inventário: repo público,
  branch main, licença MIT existente (mantida). Árvore atual é a versão
  PowerShell (Painel.ps1, Sensors.psm1/cs, tests/, config.json, xiri.json,
  VERSION 0.3.0). Workflows ativos: ci.yml (push main/PR, Pester no
  Windows, sem artefato) e release.yml (tag v*, testes PowerShell + zip
  anexado à release via softprops, sem upload de artefato do Actions).
  Releases: v0.3.0 (Latest, zip+sha256) e v0.1.0-beta. Últimos runs verdes.
  Plano: PowerShell antigo preservado em legacy/ reusando os blobs atuais;
  Rust na raiz; CI novo cargo test sem artefato; release por tag
  compilando o exe e anexando zip+sha256 à release (sem artefato do
  Actions, respeitando o teto de armazenamento da conta).
- [x] 2. Árvore nova preparada e varrida: código Rust na raiz, README novo
  em português com print, LEIA-ME genérico para o zip, .gitignore cobrindo
  target/config/recordes/exe, workflows novos (CI cargo test; release por
  tag compilando e anexando zip+sha256 à release, nenhum upload de
  artefato do Actions). Sem dado pessoal: tarifa padrão trocada para
  0,90 genérica (a config dele no PC não muda), identifier do Tauri sem
  nome pessoal, comentários genéricos, nenhum segredo/caminho pessoal.
  PowerShell antigo vai para legacy/ reusando os blobs atuais.
- [x] 3. Commit único na main via Trees API: a1f22d393c4fdd1483d3b5c792eff2be88b1f203
  (41 arquivos; editar .github/workflows com o PAT funcionou — provado).
  Árvore resultante conferida por leitura: Rust na raiz, legacy/ com o
  PowerShell inteiro, LICENSE e AGENT_PROGRESS_NOTICE preservados.
- [x] 4. Workflows seguros: CI novo (cargo test núcleo + interface, sem
  upload de artefato) rodou no push e terminou success
  (run 51848944856). Release novo só dispara em tag v* e anexa zip+sha256
  à release, sem artefato do Actions.
- [x] 5. Release v1.0.0 publicada pelo workflow de tag (run 51849420714,
  success): zip sensor-panel-1.0.0-windows.zip (1.981.539 bytes, exe da
  interface + sensor-core + LEIA-ME + LICENSE, compilado no CI a partir
  do código publicado) + .sha256 anexados à release — o upload de asset
  pelo conector não foi necessário, quem anexou foi o workflow.
  Título e notas em português aplicados via API depois do run.
- [x] 6. Verificação final: release v1.0.0 é a Latest com os 2 assets,
  README novo na main com print, CI e Release verdes, 0 artefatos do
  Actions nos dois runs, link de download responde. Pendência menor:
  a descrição do repo ainda diz "em PowerShell" — PATCH de descrição
  deu 403 (token fino não altera), ele pode trocar na página do repo
  em 1 minuto. xiri.json atualizado para o asset/exe novos (formato de
  entry "exe" não verificado no launcher).
