# Sensor Panel — análise (07/12/2026)

Repo: `sugyua/sensor-panel` — público, 3 commits, todos em 22/10/2026.
Arquivos: `SensorPanel.ps1` (615 linhas, original), `MinhaVersao/Painel.ps1` (756 linhas, personalizada), `SensorPanel.exe` (62.976 bytes), `MinhaVersao/AbrirPainel.vbs`, `README.md`, `xiri.json`. Sem licença, sem testes, sem CI.

## O que o programa faz
Painel para monitor secundário 1280×400, em PowerShell + Windows Forms. Mostra temperatura, carga e clock de CPU/GPU, RAM/VRAM, FPS e frametime. Lê de HWiNFO64, RTSS e MSI Afterburner, pela memória compartilhada do Windows, com WMI como plano B.

## O que já está bom
- A leitura do Afterburner em `MinhaVersao` é a parte mais bem feita: confere assinatura, versão, tamanho dos dados e descarta valores inválidos (NaN/Infinito).
- `MinhaVersao` é mais moderna: paleta de cores definida, cartões, gráfico de FPS dos últimos 30 s, rede (download/upload), log em `Painel.log` e mensagem clara quando o monitor não é encontrado.
- A versão original tem ícone na bandeja, fechar por Esc e por duplo clique.
- O README é honesto: diz que não foi validado no hardware e que o EXE não tem receita de compilação.

## Problemas no código — os principais

### 1. Dois programas em um, com o mesmo código copiado
As duas versões são independentes e repetem a mesma leitura do HWiNFO (mesma memória `Global\HWiNFO_SENS_SM2`, mesmos offsets, mesma lógica de escolher o sensor por pontuação). A lógica de “qual temperatura é a certa” existe duas vezes, com regras diferentes. Consertar um bug numa versão não conserta na outra.
**Fazer:** um módulo só, `Sensors.psm1`, usado pelas duas telas.

### 2. Tudo travado no seu PC
- Nomes fixos no código: Ryzen 5 5600X e RX 7800 XT — inclusive como título dos cartões em `MinhaVersao`, mesmo quando o programa já detecta o hardware real por WMI. Em outro PC, o título mente.
- Resolução fixa: só abre com exatamente um monitor secundário de 1280×400. Sem ele, fecha. Não aceita 1920×480, nem monitor principal, nem outra posição.
- Sem arquivo de configuração: limite de temperatura, intervalo de atualização e cores só mudam editando o código.
**Fazer:** `config.json` (monitor, limites, cores, intervalo) + detectar o hardware de verdade e usar o nome detectado.

### 3. Lento e trava a tela
- `MinhaVersao` roda `Get-CimInstance Win32_Processor / Win32_OperatingSystem / Win32_VideoController` a cada 1 segundo. Esses dados quase não mudam — deviam ser lidos uma vez só no início.
- A versão original faz o mesmo com `Get-CimInstance` e `Get-Counter` a cada 2 s.
- Tudo roda na mesma thread da tela: se o HWiNFO ou o Afterburner demorar, o painel congela.
**Fazer:** ler o que é fixo uma vez, ler só os sensores a cada tick, e ler em segundo plano.

### 4. Erro some em silêncio
`SensorPanel.ps1` tem vários `catch {}` vazios. Se a leitura falha, o usuário só vê `N/A` ou `--`, sem saber o motivo. `MinhaVersao` é melhor nisso (log + mensagem na barra de status), mas ainda falta dizer o que fazer.
**Fazer:** toda falha vira uma frase simples na tela, ex.: “Abra o HWiNFO e ative Shared Memory”.

### 5. Leitores frágeis
- O leitor de HWiNFO não confere o tamanho dos registros nem a quantidade — se uma versão nova mudar o formato, pode ler lixo.
- O leitor de RTSS tenta 4 conjuntos de offsets diferentes, na tentativa — quebra fácil numa atualização do RTSS.
- O clock da GPU em `MinhaVersao` pega o maior valor entre os candidatos — pode pegar o clock da memória em vez do núcleo.
**Fazer:** validar tamanho/quantidade como o Afterburner já faz, e escolher clock por nome, não por “maior valor”.

### 6. O EXE no repositório é um problema
`SensorPanel.exe` foi commitado sem receita de build. Ninguém consegue provar que ele foi gerado a partir do `.ps1` atual. É também um risco de segurança para quem baixa.
**Fazer:** tirar o EXE do repo, gerar na release via GitHub Actions, com hash SHA256.

### 7. Falta o básico de projeto
Sem licença, sem testes (`Pester`), sem `PSScriptAnalyzer`, sem CI. O `README` avisa que nada foi validado — ou seja, hoje só dá para confiar testando na mão, no seu PC.

## Problemas no visual

### Versão original (`SensorPanel.ps1`)
- Layout todo com posições fixas (x = 30, 355, 685, 1005). Qualquer mudança de fonte ou texto quebra o alinhamento.
- Tamanhos de fonte misturados: 6 a 56 pt. FPS gigante (56), resto pequeno.
- Barras finas (12 px), sem número dentro, sem gradiente.
- Alerta de temperatura só acima de 80 °C e em vermelho puro; a outra versão usa 72 °C. Inconsistente.
- Sem histórico de temperatura/carga, sem mínimo/máximo, sem rede.
- Cores: azul da CPU e verde da GPU são parecidos demais de longe.

### Versão personalizada (`MinhaVersao/Painel.ps1`) — a melhor, mas ainda dá para melhorar
- Cartões pretos sobre fundo preto, sem borda e sem canto arredondado — de longe, vira um bloco só. Só a barrinha colorida de 3 px separa.
- Barras de progresso de 5 px: finas demais para ler de longe, num monitor secundário.
- Sem mini-gráfico de temperatura e carga — só o FPS tem gráfico. Justo o que mais importa quando esquenta.
- Gráfico de FPS: escala pula (60, 90, 120…), sem marca de tempo no meio, e some quando não há jogo.
- Sem escala de DPI (`AutoScaleMode = None`): em monitor com escala 125%/150% fica pequeno ou cortado.
- Sem ícone na bandeja (a original tem), sem botão para trocar de monitor, sem ligar/desligar “sempre por cima”.
- Textos em inglês misturados com português (“FRAME TIME”, “DOWNLOAD”, “ESC | FECHAR”).

## O que eu faria — em 3 fases

### Fase 0 — arrumar a base (rápido, sem reescrever)
1. Um módulo `Sensors.psm1` para HWiNFO + Afterburner + RTSS, usado pelas duas versões.
2. `config.json`: monitor, temperatura de aviso/crítica, intervalo, cores.
3. Tirar nomes fixos de hardware; usar o nome detectado.
4. Ler dados fixos (CPU, GPU, RAM total) uma vez só.
5. Trocar `catch {}` por mensagem na tela + log.
6. Tirar o EXE do repo; publicar só na release, com hash.

### Fase 1 — visual novo, sem trocar a tecnologia
- Layout que se adapta a qualquer largura (não só 1280), mantendo 1280×400 como padrão.
- Cartões com borda leve e fundo um pouco mais claro que o fundo.
- Barras mais grossas (10–12 px), com o % dentro.
- Cores por estado, iguais nas duas versões: verde até 70 °C, âmbar 70–85 °C, vermelho acima de 85 °C.
- Mini-gráficos de temperatura e carga, além do de FPS; mínimo/máximo da sessão.
- Fonte maior para os números que importam, rótulos menores e sempre em português.
- Botões: trocar monitor, ligar/desligar “sempre por cima”, abrir configurações.
- Manter Esc para fechar + ícone na bandeja nas duas versões.

### Fase 2 — deixar profissional
- Leitura em segundo plano, tela nunca congela.
- Testes automáticos + `PSScriptAnalyzer` + GitHub Actions a cada commit.
- Release automática com ZIP + SHA256, integrada ao Xiri Launcher.
- Licença MIT no repo.

## Veredito em uma frase
O projeto funciona no seu PC, e a versão personalizada já é a melhor das duas — mas hoje são dois programas copiados, travados no seu hardware e na sua resolução, sem configuração e sem testes. O maior ganho não é um visual novo: é juntar o código num módulo só e tirar tudo que é fixo do código para um arquivo de configuração. Depois disso, o visual novo fica fácil.
