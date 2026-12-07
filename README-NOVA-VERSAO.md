# Painel de Sensores — nova versão (Fase 0 + Fase 1)

> **Só local, nada publicado no GitHub.** Esta pasta é a nova versão
> para revisar e testar no Windows. Os arquivos originais não foram
> alterados. Não há executável aqui — e não deve haver: o programa
> agora é só script, para qualquer um poder ler o que ele faz.

## O que mudou

**Antes:** dois programas separados (`SensorPanel.ps1` e
`MinhaVersao/Painel.ps1`), com o mesmo código de leitura copiado
nos dois, nomes e resolução travados no PC do autor, e erros que
sumiam em silêncio.

**Agora:** um programa só, em 3 arquivos que trabalham juntos.

| Arquivo | Para que serve |
| --- | --- |
| `Sensors.psm1` | Lê todos os sensores (HWiNFO, Afterburner, RTSS, WMI). É o único lugar com esse código — não existe mais cópia. |
| `Sensors.cs` | Os leitores em C# (HWiNFO, Afterburner, RTSS), compilados pelo `Add-Type` a partir deste arquivo. Antes viviam dentro do `Sensors.psm1`. |
| `Painel.ps1` | A tela nova, unificada. |
| `config.json` | Suas preferências: tamanho do monitor, intervalo, limites de temperatura e cores. Mude aqui, sem editar código. |
| `profiles.json` | Perfil por jogo: limites e intervalo próprios por jogo (vazio no começo). |
| `AbrirPainel.vbs` | Abre o painel com duplo clique, sem janela preta. |
| `Testar.ps1` | Roda parser, teste de fumaça, Pester e PSScriptAnalyzer. |
| `tests/` | Testes Pester do módulo e de fumaça da tela. |
| `PSScriptAnalyzerSettings.psd1` | Regras da análise estática. |
| `LICENSE` / `VERSION` | Licença MIT e versão atual (0.3.0). |
| `PUBLICAR.md` | Checklist para publicar a release 0.3.0 (só preparar, nada publicado). |
| `.github/workflows/` | CI e release (só preparados, nada publicado). |

## O que foi unificado (e as decisões)

- **Leitura de sensores:** uma regra só de pontuação para escolher o sensor certo, a mesma para HWiNFO. Antes cada versão tinha a sua.
- **Prioridade das fontes:** MSI Afterburner > HWiNFO64 > WMI. O Afterburner passa por cima quando está aberto; sem ele, vale o HWiNFO; sem os dois, o Windows (WMI).
- **Temperatura:** verde até 70 °C, âmbar de 70 a 85 °C, vermelho acima de 85 °C — igual em tudo. Antes uma versão avisava aos 72 °C e a outra só aos 80 °C. Os limites estão no `config.json` e você pode mudar.
- **Clock da GPU:** escolhido pelo nome do sensor (“GPU clock”, “GPU core clock”…), nunca pelo maior valor. Antes a versão personalizada pegava o maior valor, que podia ser o clock da memória.
- **Nomes:** CPU e GPU mostrados são os detectados no seu PC. Nada de nome fixo no código.
- **Monitor:** procura o secundário do tamanho do `config.json` (padrão 1280×400). Se não achar, usa o maior secundário que houver e **avisa** na barra de status. Só usa o principal se não houver secundário — e avisa também. Antes, sem o monitor exato, o programa só fechava.
- **Erros:** nada some em silêncio. Se faltar sensor, a barra de status diz o que fazer, em português simples (“Abra o HWiNFO64 e ative Shared Memory Support”). Tudo também vai para o `Painel.log`.
- **Desempenho:** nome da CPU/GPU e memória total são lidos uma só vez no início. Por segundo, só há 1 consulta ao sistema (memória usada) mais as leituras rápidas de memória compartilhada.
- **Sem administrador:** a versão nova não pede elevação. A original pedia.

## Visual novo

- Cartões com borda leve e fundo um pouco mais claro que o fundo preto — dá para ver onde começa e termina cada cartão.
- Barras grossas (12 px) com o % escrito dentro, legível de longe.
- Mini-gráficos de temperatura e carga da CPU e da GPU, e de uso da RAM (últimos 60 s), além do gráfico de FPS dos últimos 30 s. O gráfico de FPS agora diz “Sem jogo no momento” em vez de ficar em branco.
- Mínimo e máximo de temperatura da sessão, e recorde de FPS da sessão.
- Tudo em português. Layout em % da largura: funciona em 1280×400 e se adapta a outra largura sem quebrar.
- Esc fecha, duplo clique fecha, ícone na bandeja com “Fechar”, e botão direito com “Sempre por cima” (liga/desliga) e “Fechar”.

## Como testar no Windows

1. Copie esta pasta inteira para o PC (os 4 arquivos juntos — `Painel.ps1` precisa do `Sensors.psm1` e do `config.json` na mesma pasta).
2. Abra o MSI Afterburner e o HWiNFO64 (ou só um dos dois). No Afterburner, deixe os sensores ativos na aba Monitoring. No HWiNFO, ative Shared Memory Support.
3. Dê duplo clique em `AbrirPainel.vbs`. Se preferir, abra o PowerShell na pasta e rode:
   ```powershell
   powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Painel.ps1
   ```
4. Confira: nomes da CPU e da GPU certos, temperaturas e cargas mudando a cada segundo, gráfico de FPS parado sem jogo e andando com jogo aberto, rede subindo ao baixar algo.
5. Feche com Esc. Se algo der errado, veja o `Painel.log` na mesma pasta e a mensagem na barra de status.

## Versão 0.2.0 — as 10 melhorias (e o contador de internet)

**1. Mini-gráficos com escala automática.** Cada mini-gráfico usa o mínimo e o máximo do próprio histórico (com margem). Uma temperatura que vai de 42 para 45 graus agora aparece subindo, em vez de uma linha reta no fundo. O valor atual aparece na ponta, com um ponto. No começo, enquanto só há 1 amostra, aparece "coletando dados...".

**2. Leitura em segundo plano.** A leitura dos sensores roda num runspace separado e deixa o resultado numa tabela. A tela só lê essa tabela a cada segundo. Se a fonte travar, a tela continua respondendo e a barra de status mostra "Atualizando... (a leitura está demorando)" quando o dado passa de 3 segundos. Funciona no Windows PowerShell 5.1.

**3. Testes automáticos.** Pasta `tests/` com testes Pester (31 testes do módulo + 13 de fumaça) e o `Testar.ps1` na raiz, que roda parser + fumaça + Pester + PSScriptAnalyzer (se instalados). O teste de fumaça confere o que já quebrou o painel duas vezes: sintaxe, BOM UTF-8, chaves da paleta e `catch` vazio. Para rodar: `powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Testar.ps1`. Se o Pester não estiver instalado, ele avisa e roda só o resto. Para instalar: `Install-Module Pester -Force -Scope CurrentUser`.

**4. FPS útil sem jogo.** Sem jogo, o cartão mostra "SEM JOGO" em vez de "--". Com jogo, mostra a média e o 1% low (o pior 1% dos quadros) e o recorde da sessão, que já existia e foi mantido.

**5. Configuração na tela.** Botão direito > "Configurações...": escolher o monitor (lista os monitores do PC), limite de aviso e de crítico, intervalo de atualização, "sempre por cima" e "iniciar com o Windows". Salva no `config.json` e aplica na hora, sem fechar e abrir.

**6. Ventoinha e potência.** Nova linha em cada cartão ("VENT 1200 RPM | 65 W"). Fontes conferidas antes de usar: HWiNFO tipo 3 = ventoinha e tipo 5 = potência; Afterburner 0x10 = ventoinha %, 0x11 = ventoinha RPM e 0x60 = potência da GPU. Ventoinha e potência da CPU pelo Afterburner não têm SourceId próprio documentado, então o fallback é pelo nome do sensor. Se a fonte não tiver o sensor, mostra "--" sem erro e sem quebrar o resto. No PC do Marcio, a fonte é o Afterburner: ventoinha e potência da GPU devem aparecer se estiverem ativas na aba Monitoring; se não aparecerem, ative-as lá ou abra o HWiNFO.

**7. Alerta de verdade.** Quando a CPU ou a GPU passa do limite crítico, a faixa do cartão pisca em vermelho, a barra de status mostra "ALERTA: CPU a 87°C" e o `Painel.log` registra o pico. O alerta dispara uma vez por travessia e só volta a disparar depois que a temperatura cai abaixo do aviso.

**8. Clock em MHz quando baixo.** Abaixo de 1000 MHz, mostra "160 MHz" em vez de "0,16 GHz". Vale para CPU e GPU.

**9. Iniciar com o Windows.** Botão direito > "Iniciar com o Windows" (e na janela de configurações). Cria um atalho na pasta Inicializar do Windows apontando para o `AbrirPainel.vbs`. Não mexe no registro. A barra de status confirma quando liga/desliga.

**10. Publicar direito (só preparado, nada publicado).** Licença MIT (`LICENSE`), versão (`VERSION`, 0.2.0), `.github/workflows/ci.yml` (roda `Testar.ps1` a cada push/PR) e `.github/workflows/release.yml` (na tag `v*`, roda os testes, gera o ZIP e o SHA256 e publica a release). Nenhum EXE em lugar nenhum. Nada foi enviado ao GitHub: os arquivos estão só nesta pasta, para revisão.

**11. Contador de internet desde que o PC ligou.** No cartão Desempenho, abaixo de download/upload: "USADO DESDE QUE LIGOU: 12,34 GB" e o detalhe "↓ 10,20 GB | ↑ 2,14 GB". Usa os contadores do próprio Windows, que já zeram quando o PC liga — por isso não há baseline na abertura do painel e nada é salvo em arquivo: o total é desde que ligou, não desde que o painel abriu. Soma todas as interfaces ativas (sem loopback e sem túnel). Se um adaptador reiniciar e o contador cair, o total não volta para trás: o que já foi usado continua contando, e o log/barra de status avisam que houve a correção. A linha do recorde da sessão foi para a mesma linha da média/1% low, para caber tudo sem cortar nada.

## Versão 0.3.0 — as 20 melhorias

**11. Nome do jogo na tela.** O cartão Desempenho mostra o jogo que o
RTSS está capturando (ex: `DESEMPENHO · PummelParty.exe`). O leitor
RTSS já tinha a entrada do app com o nome do processo — agora o C#
lê esse nome da memória compartilhada. Se o RTSS não disser o nome,
o plano B é o processo com mais uso de GPU (contador do Windows).
A média e o 1% low são guardados por jogo na sessão: trocar de jogo
não mistura os números.

**12. Clique no cartão para ver detalhes.** Clicar na CPU abre uma
janelinha com temperatura e carga por núcleo (quando o HWiNFO tiver
os sensores "Core #0", "Core #1"...). Clicar na GPU mostra hotspot,
clock da memória, ventoinha e potência. Sem dados, mostra "--" com
uma explicação, sem erro.

**13. Resumo da sessão salvo.** Ao fechar, o painel grava em
`sessoes.json` (na pasta do painel): data, duração, jogo mais
jogado, pico de temp CPU/GPU, FPS médio e GB usados. Botão direito
> "Ver último resumo" mostra a última sessão.

**14. Ponto quente da GPU (hotspot/junction).** Lido do HWiNFO
(rótulo hotspot/junction, que antes era filtrado fora) e mostrado
como "HOTSPOT 65°C" abaixo da temp da GPU, com cor própria de aviso
(âmbar; vermelho quando passa do crítico). Sem sensor, mostra "--".

**15. Disco e SSD.** Uma linha no cartão de Memória, para não quebrar
o 1280×400: "DISCO C: 120 GB livres de 500 GB | SSD 41°C". Espaço
livre do disco do sistema e temperatura do SSD/NVMe quando houver
sensor no HWiNFO.

**16. Ping.** Medido a cada 5 s em segundo plano (gateway da casa e
8.8.8.8, vale o menor) e mostrado em ms no cartão Desempenho
("PING 12 ms"). Sem internet, "--".

**17. Temas e letras maiores.** Na janela de configurações: tema
Escuro (padrão, usa as cores do seu `config.json`), Claro e
Daltônico (azul/laranja/verde-azulado, pensado para quem confunde
verde com vermelho). Opção "Letras grandes" aumenta as fontes em
20%. Tudo salvo no `config.json` e aplicado sem reabrir.

**18. O painel gastar menos do próprio PC.** Intervalo adaptável
(ligado por padrão, desligável nas configurações): 1 s com jogo,
2 s sem jogo e com temperaturas estáveis (variando 1 °C ou menos em
10 s). A barra de status mostra o uso do próprio painel ("Painel:
0,8% CPU | 92 MB").

**19. Ver o painel no celular.** Servidor web local mínimo
(`http://localhost:8080`, porta no `config.json`), desligado por
padrão. Liga nas configurações ("Ver no celular/navegador"). A
página mostra os mesmos números e atualiza a cada 2 s. **Aviso:
é só na rede de casa e não tem senha — não abra a porta no
roteador nem use fora de casa.** No celular, abra
`http://IP-DO-PC:8080` (o IP do PC aparece no `Painel.log` quando
o servidor liga). Se o Windows não deixar escutar na rede (precisa
de administrador), o servidor cai sozinho para `localhost` (só no
próprio PC) e avisa na barra de status.

**20. Publicar de verdade (só preparado).** A release 0.3.0 está
pronta para publicar: notas da versão, ZIP + SHA256 e o checklist
com os comandos exatos em `PUBLICAR.md`. Nada foi enviado ao
GitHub.

**21. Gargalo em linguagem simples.** Na barra de status: "CPU
segurando a GPU" (CPU > 90% e GPU < 70%), "GPU no limite" (GPU >
90% e CPU < 70%) e "Memória cheia" (RAM > 90%).

**22. Aviso antes de esquentar.** Se a temperatura subir mais de
2 °C em 10 s e já estiver perto do aviso (a 5 °C dele), a barra de
status mostra "Subindo rápido" antes de chegar no crítico.

**23. Recordes de todos os tempos.** `recordes.json` guarda maior
temp CPU/GPU, melhor FPS e maior carga CPU/GPU. Atualiza ao fechar
e na hora que o recorde é batido, e a tela mostra "Novo recorde!"
por 10 segundos.

**24. Modo compacto.** Botão direito > "Modo compacto" (ou tecla
M): esconde o gráfico, os mini-gráficos e a rede, e a janela
encolhe para só temperaturas + FPS. O mesmo menu (ou M de novo)
volta ao normal.

**25. Copiar os números.** Botão direito > "Copiar resumo" (ou
tecla C) copia um texto curto com temps, FPS, uso e GB para a área
de transferência.

**26. Atalhos no teclado.** P pausa/retoma a atualização, C copia
o resumo, M alterna o modo compacto. Os atalhos aparecem na dica da
barra de status ("P pausa | C copia | M compacto | ESC fecha").

**27. Suporte a notebook.** Quando há bateria, a barra de status
mostra "Bateria 82% (carregando)". Quando há duas GPUs, mostra
qual está ativa (integrada/dedicada — a pista é pelo nome). No
desktop, sem bateria e com uma GPU só, tudo fica escondido, sem
erro.

**28. Perfil por jogo.** `profiles.json` guarda, por nome de jogo,
limites de aviso/crítico e intervalo próprios. Quando o jogo abre,
o perfil é aplicado sozinho; quando fecha, voltam os limites
normais. Exemplo de entrada (edite o arquivo):
```json
[{"Jogo":"PummelParty.exe","Aviso":65,"Critico":80,"IntervaloMs":500}]
```

**29. Miolo em C#.** Os leitores C# que viviam dentro do
`Sensors.psm1` (HWiNFO/Afterburner/RTSS) foram extraídos para o
arquivo `Sensors.cs`, compilado pelo `Add-Type` a partir do
arquivo, com os mesmos comportamentos e testes. O painel continua
em PowerShell: **a reescrita completa em WPF é um projeto à parte**,
não é este arquivo.

**30. Ajuda dentro do painel.** Botão direito > "Ajuda: o que
significa cada número" abre uma janela com a explicação simples de
cada métrica (temperatura, carga, clock, VRAM, FPS, 1% low, ping,
GB e as outras).

## Se o antivírus apagar os arquivos

O Avast (e às vezes o Defender) pode apagar os arquivos `.ps1`,
`.vbs` e `.bat` do painel, achando que é vírus. Não é: o painel só
lê os sensores do PC. Se os arquivos sumirem da pasta, abra o
antivírus, vá em Quarentena, restaure os arquivos e coloque a pasta
do painel nas exceções. Depois extraia o ZIP de novo.

## Como testar a 0.3.0 no Windows

1. Rode `Testar.ps1` primeiro (no PowerShell, na pasta): tem que dar
   "Tudo certo." e 92 testes passando.
2. Abra o painel pelo `AbrirPainel.vbs` e abra um jogo: o cartão
   Desempenho tem que mostrar o nome do jogo (ex: `PummelParty.exe`)
   e a média/1% low desse jogo. Feche o jogo e abra outro: os números
   recomeçam para o jogo novo.
3. Clique no cartão da CPU e no da GPU: as janelinhas de detalhes
   têm que abrir. Sem sensor por núcleo ou sem hotspot, tem que
   aparecer "--" com explicação, sem erro.
4. Feche o painel com Esc e confira o `sessoes.json` na pasta (data,
   duração, jogo, picos, FPS médio, GB). Abra de novo e use botão
   direito > "Ver último resumo".
5. Hotspot: confira a linha "HOTSPOT" no cartão da GPU. Se aparecer
   "--", o HWiNFO não tem esse sensor nesta placa.
6. Disco: confira a linha "DISCO C:" no cartão de Memória (GB livres
   e, se houver, a temperatura do SSD).
7. Ping: confira "PING -- ms" virar um número com internet, e voltar
   a "--" sem internet (desligue o Wi-Fi/cabo e espere 5 s).
8. Configurações: troque o tema para Claro e marque "Letras grandes"
   — a tela muda na hora, sem fechar. Teste o Daltônico também.
   Volte para Escuro depois.
9. Intervalo adaptável: sem jogo e com tudo estável, a barra de
   status continua mostrando o uso do painel ("Painel: ...% CPU").
   Com jogo, a atualização volta a 1 s.
10. Servidor web: marque "Ver no celular/navegador" nas configurações
    e abra `http://localhost:8080` no navegador do PC. No celular, na
    mesma Wi-Fi, abra `http://IP-DO-PC:8080`. Desmarque depois.
11. Gargalo e subida rápida: jogue algo pesado e veja a barra de
    status. Para forçar o "Subindo rápido", esquente a CPU (jogo
    pesado) e observe antes de chegar no aviso.
12. Recordes: jogue e confira o `recordes.json` na pasta. Quando
    bater um recorde, aparece "Novo recorde!" na barra de status.
13. Modo compacto: botão direito > "Modo compacto" (ou M). A janela
    encolhe e some o gráfico, os mini-gráficos e a rede. M de novo
    volta ao normal.
14. Copiar: aperte C e cole (Ctrl+V) no Bloco de Notas — tem que vir
    o texto curto com temps, FPS, uso e GB.
15. Pausa: aperte P — os números param e a barra diz "Pausado". P de
    novo retoma.
16. Perfil por jogo: edite o `profiles.json` com o exemplo do item 28
    (nome do seu jogo), abra o jogo e confira na barra de status ou
    no log que o perfil foi aplicado; feche o jogo e confira que
    voltou ao normal.
17. Ajuda: botão direito > "Ajuda: o que significa cada número".
18. Para atualizar da versão anterior: extraia o ZIP novo e rode o
    `Atualizar.bat`.

## Como testar a 0.2.0 no Windows

1. Rode `Testar.ps1` primeiro (no PowerShell, na pasta): tem que dar "Tudo certo." e 92 testes passando.
2. Abra o painel pelo `AbrirPainel.vbs` e deixe rodar 1 minuto: os mini-gráficos têm que começar a subir e descer (não ficar uma linha reta no fundo) e mostrar o valor na ponta.
3. Sem jogo: o cartão tem que dizer "SEM JOGO". Com jogo: média, 1% low e recorde.
4. Botão direito > "Configurações...": troque o aviso para 50 °C e veja a cor da temperatura mudar; volte para 70 °C depois. Salvar não pode fechar o painel.
5. Ventoinha e potência: confira a linha nova nos cartões. Se aparecer "--", ative os sensores "Fan speed", "Fan tachometer" e "Power" no Afterburner (aba Monitoring) ou abra o HWiNFO.
6. Alerta: baixe o crítico para 40 °C nas configurações (a temperatura real é 42-43 °C) e veja a faixa piscar e o log registrar o pico. Depois volte o crítico para 85 °C.
7. Clock da GPU em repouso: tem que mostrar "160 MHz" (ou parecido), não "0,16 GHz".
8. Botão direito > "Iniciar com o Windows": marque, feche o painel, confira se apareceu o atalho na pasta Inicializar (`Win+R`, digite `shell:startup`), depois desmarque.
9. Internet: baixe um arquivo e veja o total "USADO DESDE QUE LIGOU" subir. Reinicie o PC e confira se zerou.
10. Para atualizar da versão anterior: extraia o ZIP novo e rode o `Atualizar.bat`.

## O que ainda falta / limitações conhecidas

- **Não testado na tela:** este Linux não roda WinForms. A sintaxe foi validada, os 92 testes passaram e a lógica foi testada isolada, mas a tela, os sensores reais e o monitor só dá para testar no Windows do Marcio.
- O leitor de RTSS ainda tenta 4 conjuntos de posições na memória — é o jeito que o original fazia e pode quebrar numa atualização do RTSS.
- O HWiNFO valida o formato antes de ler, mas se uma versão nova mudar o formato, o painel avisa e cai para o Afterburner/WMI.
- Ventoinha e potência dependem da fonte: nem toda placa publica esses sensores no Afterburner. O HWiNFO costuma ter mais.
- **Ventoinha da CPU sem fonte:** o Afterburner não tem um sensor próprio documentado para a ventoinha da CPU — o painel tenta pelo nome do sensor, e o HWiNFO é a fonte mais confiável. Sem sensor, mostra "--".
- **Hotspot sem sensor:** nem toda placa publica o hotspot no HWiNFO. Sem ele, a linha mostra "HOTSPOT --" e os detalhes da GPU explicam o motivo.
- **Temperatura por núcleo:** depende do HWiNFO ter os sensores "Core #0", "Core #1"... Sem eles, os detalhes da CPU mostram "--" com explicação.
- **Bateria e GPU ativa:** a bateria só existe em notebook; a pista "integrada/dedicada" é pelo nome da GPU, não uma certeza do Windows.
- **Nome do jogo (fallback):** se o RTSS não disser o nome, o painel usa o processo com mais uso de GPU — em jogo com launcher (o launcher pode aparecer no lugar do jogo) o nome pode ser o do launcher.
- **Servidor web:** sem senha e só na rede de casa. O endereço `http://+:PORTA/` (rede) precisa de administrador no Windows; sem ele, o servidor cai sozinho para `localhost` (só no próprio PC) e avisa.
- O PSScriptAnalyzer não foi instalado neste Linux (falta de espaço em /tmp). O `Testar.ps1` avisa e pula essa parte; no CI do GitHub ele roda.
- CI e release só preparados: nada foi enviado ao GitHub.
- A reescrita completa em WPF continua sendo um projeto à parte: a 0.3.0 só tirou os leitores C# para o `Sensors.cs`.

## Changelog

### Fase 0 — arrumar a base
- Módulo único `Sensors.psm1` (HWiNFO + Afterburner + RTSS + WMI).
- `config.json` com monitor, intervalo, limites de temperatura e cores.
- Nomes de hardware detectados, nunca fixos.
- Dados fixos lidos uma vez e em cache; 1 consulta ao sistema por segundo.
- Erros em português simples na tela e no `Painel.log`; fim dos `catch` vazios.
- Validação de tamanho/quantidade no HWiNFO, igual à que já existia no Afterburner.
- EXE fora: não há executável nesta versão.

### Fase 1 — visual novo
- Um painel só, layout proporcional (grade em %), cartões com borda.
- Barras grossas com % dentro; cores por estado (70/85 °C) iguais em tudo.
- Mini-gráficos de temperatura, carga e RAM; mín/máx da sessão; recorde de FPS.
- Monitor com reserva (maior secundário, depois principal) sempre avisando.
- Bandeja, “sempre por cima”, Esc e duplo clique para fechar.

### Versão 0.3.0 — as 20 melhorias
- Nome do jogo na tela (RTSS + fallback pelo processo com mais GPU) e média/1% low por jogo na sessão.
- Detalhes por clique: por núcleo na CPU; hotspot, clock da memória, ventoinha e potência na GPU.
- Resumo da sessão em `sessoes.json` e menu "Ver último resumo".
- Hotspot da GPU com cor própria de aviso.
- Disco C: e temperatura do SSD/NVMe no cartão de Memória.
- Ping (gateway + 8.8.8.8) no cartão Desempenho.
- Temas Escuro/Claro/Daltônico e "Letras grandes" nas configurações, sem reabrir.
- Intervalo adaptável (1 s com jogo, 2 s sem jogo e estável) e uso do próprio painel na barra de status.
- Servidor web local (desligado por padrão) para ver no celular/navegador da rede de casa.
- Gargalo em linguagem simples na barra de status.
- Aviso "Subindo rápido" antes do crítico.
- Recordes de todos os tempos em `recordes.json`, com "Novo recorde!" na tela.
- Modo compacto (menu e tecla M).
- "Copiar resumo" (menu e tecla C).
- Atalhos: P pausa/retoma, C copia, M compacto.
- Bateria e GPU ativa (integrada/dedicada) em notebooks.
- Perfil por jogo em `profiles.json`.
- Leitores C# extraídos para `Sensors.cs` (a reescrita completa em WPF é um projeto à parte).
- Ajuda dentro do painel ("Ajuda: o que significa cada número").
- Release 0.3.0 pronta para publicar (`PUBLICAR.md`), sem envio ao GitHub.
- Testes: de 44 para 92 no Pester.

### Versão 0.2.0 — as 10 melhorias + contador de internet
- Mini-gráficos com escala automática do histórico e valor atual na ponta.
- Leitura em segundo plano (runspace) com "atualizando..." se o dado passar de 3 s.
- Testes Pester (44 testes) + `Testar.ps1` + PSScriptAnalyzer + CI no GitHub.
- FPS: "SEM JOGO" sem jogo; média, 1% low e recorde com jogo.
- Janela de configurações (monitor, limites, intervalo, sempre por cima, início com Windows).
- Ventoinha (RPM/%) e potência (W) de CPU e GPU, com "--" quando a fonte não tem.
- Alerta: faixa do cartão pisca, status e log do pico, uma vez por travessia.
- Clock abaixo de 1000 MHz mostrado em MHz.
- Iniciar com o Windows via atalho na pasta Inicializar (sem registro).
- Licença MIT, VERSION 0.2.0, workflows de CI e release (só preparados).
- Contador de internet desde que o PC ligou (GB, com detalhe download/upload), com proteção contra queda do contador.
