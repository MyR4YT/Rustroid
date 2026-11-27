# Player desktop visual/sonoro

O crate `catroid-player` abre projetos `.catrobat` numa janela Macroquad e reproduz áudio com Rodio. O núcleo `catroid-project` continua headless e não depende de GPU, janela ou dispositivo de áudio.

## Executar

```bash
export PATH="$HOME/.rustup/toolchains/stable-x86_64-pc-windows-msvc/bin:$PATH"
cargo run --release -p catroid-player -- "C:/caminho/projeto.catrobat" [cena]
```

- Mouse: botão esquerdo para down/drag/up; multitouch usa os IDs dos toques.
- `Esc` ou fechar a janela encerra a simulação cooperativamente.
- `--tap x,y`: injeta down/up nas coordenadas lógicas do Catroid.
- `--frames N`: fecha após N frames apresentados pela janela.
- `--screenshot arquivo.png`: exporta o conteúdo renderizado antes de `next_frame()`.
- `--render-scale 0.1..1.0`: escala opcional do render target; o default é `1.0`, sem reduzir resolução.
- `CATROID_TRACE_RENDER=1`: registra preload, `draw_ms`, `frame_ms`, sprites, cortes e texturas ausentes.
- `CATROID_VSYNC=1`: reativa o vsync do driver; o default usa `swap_interval=0` e limitador próprio de 60 Hz.
- `CATROID_DISABLE_AUDIO=1` e `CATROID_NO_PRELOAD=1`: switches somente para diagnóstico comparativo.

Exemplo verificado:

```bash
./target/release/catroid-player.exe \
  "C:/Users/Gilvania/Downloads/pvz picnic demo.catrobat" menu \
  --tap "-446,124" --frames 30 \
  --screenshot C:/Users/Gilvania/AppData/Local/hermes/cache/scratch/catroid-player-pvz.png
```

Resultado: 25 sprites, zero texturas ausentes, dois OGGs reproduzidos, zero erros e zero bricks sem suporte. O tap no primeiro frame terminou em `1-8`; o CLI headless reproduziu o mesmo caminho, portanto não é divergência do player.

## Arquitetura

- `StepRunner::run_observed` executa o scheduler real numa thread a 60 Hz, com catch-up limitado após atrasos. Ações comuns seguem uma por frame como no `SequenceAction`; controles `if`/loops são encadeados e o modo temporal físico é aplicado por sprite, não ao projeto inteiro.
- O observer só publica estados pós-passo, inclusive após trocar de cena. Eventos de física são despachados após o solver e condições são reavaliadas ao retomar uma cena.
- O callback injeta `RuntimeEvent` e envia `FrameSnapshot` por `sync_channel(1)`. Se o render atrasar, `try_send` descarta o snapshot novo em vez de acumular uma fila ilimitada; o relatório mostra `snapshots_descartados`.
- Snapshots incluem apenas instâncias ativas. Excluir um clone também remove suas assinaturas e condition triggers, evitando que tiros mortos continuem nos caminhos quentes.
- O player consome sons com `take_sound_events`/`take_sound_stop_events` e limpa contatos/históricos transitórios por frame; headless preserva os relatórios completos.
- Áudio usa um canal separado e ordenado, portanto drops de vídeo não perdem `PlaySound`/`StopSound`. Fechar os canais chama `Execution::finish()`.
- A apresentação usa `swap_interval=0` e `pace_frame` com sleep + pequeno spin para manter 60 Hz sem esperar múltiplos de vsync. `CATROID_VSYNC=1` ativa o modo antigo.
- Texturas da cena são precarregadas antes dos novos draws/sons; o modo lazy continua como fallback. O render target usa `Nearest`, corte conservador fora da tela e escala configurável sem alterar o input.
- Texturas e bytes de som tentam `<cena>/images|sounds/arquivo` e o caminho legado sem cena. Falhas são cacheadas para não repetir I/O por frame.
- `SoundEvent.file_name` preserva o asset real, enquanto `sound` mantém o nome lógico. Sons da cena anterior são parados na transição.

## Cobertura atual

- Vídeo: letterbox, coordenadas Y invertidas, z-index, looks de originais/clones, escala, rotação `ALL_AROUND`, flip esquerdo/direito, visibilidade, transparência, brilho básico e overlays de texto com alinhamento/cor.
- Áudio: MP3, Ogg Vorbis e WAV via Rodio 0.21.1/Symphonia; um `Sink` por reprodução e parada por `(cena,arquivo)`. A ausência de dispositivo é reportada sem derrubar o vídeo.
- Testes: imagem real extraída do `.catrobat`, viewport/culling/cores, parada de áudio por cena, amostras reais de OGG/MP3 e observers sem estado pré-passo.
- Workspace: **147 testes** em release, incluindo 78 do núcleo, 35 projetos reais, 3 regressões visuais e 6 do player.

## Desempenho verificado

- Antes da correção de apresentação, o `Survival` tinha mediana de `frame_ms=46,741`; com `swap_interval=0` e limitador próprio, ficou em **16,667 ms** em resolução cheia.
- Smoke final do `Survival` com ações imediatas: 180 frames apresentados, 215 frames de simulação, 35 snapshots descartados, 161 texturas precarregadas, zero erros/bricks pendentes/ausências; mediana de `draw_ms=0,723` e `frame_ms=16,667`, sem screenshot no caminho medido.
- PVZ `1-8`: 120 apresentados, 189 simulados, 68 descartados, 63 texturas, zero erros/ausências; mediana de `frame_ms=16,667`.
- O fade do `Survival` foi medido em **144 frames** após separar o modo físico por sprite; antes, dois `GlideToBrick` ativavam esse modo até no Fade e alongavam o loop para 193 frames.
- Stress de churn com 2.000 frames, clones/sons/broadcasts e apenas 2 instâncias ativas: **352,9 ms → 26,6 ms** no total; os últimos 50 frames caíram de **0,359 ms para 0,0285 ms/frame**. O snapshot deixou de carregar 1.001 instâncias mortas e passou a conter somente 2 ativas.
- Repita com `cargo test --release -p catroid-project --test churn_benchmark -- --ignored --nocapture`.
- Esses números são do modo em regime; startup/preload e encerramento ficam fora da mediana, não são vendidos como FPS constante.

## Limites explícitos

- Matiz/shader de cor, pen, stitching, câmera, vídeo, fonte visual do Catroid e efeitos libGDX completos ainda não foram portados.
- `SoundManager` completo ainda não existe: sem cap global de sete players, stop-all e política de restart. A espera lógica de `PlaySoundAndWaitBrick` usa metadados do núcleo e não mede o término do dispositivo.
- Não há editor, shell Android ou pacote APK; o player é um backend desktop inicial, não o Pocket Code completo.
- Rodio 0.22/0.23 exige Rust 1.87; a versão está fixada em 0.21.1 para preservar o MSRV 1.86 do workspace.
- `get_screen_data()` deve ser chamado antes de `next_frame()`; capturar depois produz apenas o buffer limpo.
