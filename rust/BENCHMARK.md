# Benchmark do vertical slice

## Método

- Host: Windows 10, `stable-x86_64-pc-windows-msvc`, Rust 1.93.1.
- Perfil: `release`, `opt-level = 3`, Thin LTO, `codegen-units = 1`.
- Execução: `cargo run -p catroid-cli --release --bin bench -- 200000`.
- 1.000 avaliações de aquecimento por caso; 200.000 avaliações medidas.
- `black_box` no resultado para impedir eliminação indevida das chamadas.
- Comparação entre a mesma AST Rust com e sem constant folding.
- Ambos os lados usam `ArithmeticMode::FastF64` explicitamente; o folding estrito padrão não contamina essa medição.

## Saída observada mais recente

```text
iterações por caso: 200000
constante, sem folding: 69.178 ms (345.9 ns/eval)
constante, com folding: 2.074 ms (10.4 ns/eval)
dinâmica, sem folding: 49.193 ms (246.0 ns/eval)
dinâmica, com folding: 48.881 ms (244.4 ns/eval)
```

## Leitura honesta

- Tempo total da fórmula constante: **33,35× menor** com folding (`69,178 / 2,074`).
- Pela razão dos valores ns/eval arredondados: 33,26×; a diferença vem do arredondamento dos campos.
- A fórmula dinâmica não tem subárvore constante relevante. Nesta amostra ficou 0,65% mais rápida; na anterior ficou 3,0% mais lenta. Essa oscilação **não demonstra ganho nem regressão** e exige repetições antes de qualquer conclusão.
- O teste não mede JVM/APK, renderização, stage, física ou um jogo Catrobat. Não é válido afirmar que o aplicativo Rust é 33,35× mais rápido que o Catroid original.
- O custo do modo `Decimal128` não foi comparado nesta execução; ele existe para compatibilidade e não deve ser confundido com o caminho rápido.

## Correlação funcional

Os mesmos **133 testes** passaram nos perfis debug e release.

## Benchmark condicional ainda não satisfeito

- `testBroadcastSpeed.catrobat`: 198 bricks, 290 passos, 97 frames, 20 broadcasts e quatro avaliações condicionais.
- Resultado release: Fast=18 e Slow=18; a asserção exige Fast ≥ 2×Slow e falha.
- O dirty tracking evita avaliações desnecessárias, mas não reproduz a vantagem temporal do libGDX nem comprova ganho de FPS.

## Escala de clones: antes/depois do conjunto ativo

- Comando: `./target/release/clone_bench.exe 1,10,100,1000`, mediana de cinco execuções após aquecimento, mesma carga e quatro broadcasts.
- 1 clone: 0,045 ms → 0,040 ms.
- 10 clones: 0,095 ms → 0,089 ms.
- 100 clones: 0,776 ms → 0,757 ms.
- 1.000 clones: **13,650 ms → 8,736 ms**, **1,5625× / 36,00% menos tempo**; 2.021 frames, 7.018 bricks e todos os clones ativos.
- O custo por clone no caso 1.000 caiu de 13,650 µs para 8,736 µs. Os casos pequenos são sensíveis a ruído e não provam ganho consistente.
- A otimização usa `Rc<Sprite>`, jump tables em cache e `BTreeSet` de tarefas ativas com iteração dinâmica compatível com a ordem anterior.
- É tempo de simulação do scheduler, não FPS de renderização nem benchmark de memória.

## Medição atual de clones após `objectToClone`

- Três processos separados de `./target/release/clone_bench.exe 1000`, cada um com mediana de cinco execuções após aquecimento: **9,314 ms**, **9,258 ms** e **9,494 ms**.
- Mediana central dos processos: **9,314 ms**; 2.021 frames, 7.018 bricks, quatro broadcasts e 1.000 clones ativos, com asserção válida.
- Essa amostra não deve ser comparada como regressão ou ganho definitivo contra uma única medição antiga de 8,736 ms; o próprio intervalo dos processos mostra a necessidade de repetição.

## Mutações de listas e medição adicional de clones

- Os quatro fixtures oficiais de mutação somam **40/40 asserções internas**; toda a suíte tem 133 testes em debug/release.
- `AddItem` converte raízes booleanas em texto `true/false`, enquanto fórmulas normais continuam avaliando booleanos como `1/0`. O folding agora preserva essas raízes, sem afetar aritmética.
- Uma execução adicional de `clone_bench 1,10,100,1000`, mediana de cinco repetições por caso, mediu 1.000 clones em **10,729 ms** (mínimo 9,962; máximo 11,895), 2.021 frames, 7.018 bricks e todos os clones ativos. É uma única amostra de processo, não substitui a mediana central de três processos nem prova regressão.

## Rapier2D: física real e escala medida

- Dezessete fixtures reais passam, incluindo 11/11 de `catrobatTests/physics`. Além dos sete de glide/velocidade, `testTouchesActorOrObjectWithRotation` fecha com `rotation=70` usando `TapAtBrick`, `WhenTouchDownScript` e narrow phase poligonal. A suíte tem 133 testes em debug/release.
- O recorte alfa com monotonic chain e redução máxima 512 transforma telas 1080×1794 em hulls de ~26×26 com offset. Rapier mantém decode antecipado; a colisão visual carrega por `(cena,sprite,look)` apenas após overlap AABB, com `Arc<CollisionAsset>` compartilhado entre clones.
- No PVZ, a primeira versão eager por cena levou **4,22 s** no teste dos dois caminhos; o lazy por look reduziu para **0,66 s**. O workspace release inteiro termina os 33 projetos reais em **0,58 s**. No CLI `menu → 1-1`: carga 163,607 ms, execução/hidratação 132,832 ms.
- `physics_bench 1,10,100,1000`, 120 passos e três amostras: antes, com quatro subpassos TGS, **0,329 / 0,717 / 4,171 / 38,355 ms**; depois, com oito, **0,401 / 0,839 / 4,581 / 48,010 ms**.
- Caso 1000 com oito: 0,40009 ms por passo e 0,400 µs por corpo-passo, **25,17% mais tempo** que a medição com quatro. Os oito subpassos fecham o fixture de gravidade em 659; o custo é explícito e ainda não mede renderização, FPS nem o APK/Box2D.
- Clone benchmark posterior: 1.000 clones em 11,781 ms (11,513–15,649), todos ativos e 7.018 bricks. O caminho sem física evita relatório O(n) por frame.
- Duststorm: **359 bricks/417 passos/30 frames**, 28 AABB, 191 condições, um fresh-start/um resume, dois corpos e nove passos físicos, zero erros e nenhum brick sem suporte no caminho. Carga 114,232 ms; execução 18,440 ms. A carga é amostra única, não evidência de regressão.

## StopSound, z-order e probe Duststorm anterior

- Três regressões cobrem StopSound por arquivo, oito projetos de limites de z-index e mudança do alvo de toque; a suíte tem 94 testes em debug/release. Nenhum `.catrobat` upstream contém esses bricks.
- Duststorm release: **356 bricks/417 passos/30 frames**, 28 AABB, 191 condições, um fresh-start/um resume, **somente 3 bricks de física sem suporte** e zero erros. Carga 95,085 ms; execução 10,927 ms.
- Clone benchmark adicional: 1.000 clones em 13,003 ms, mínimo 12,910 e máximo 23,035; todos ativos e 7.018 bricks. A dispersão impede concluir regressão ou ganho por uma única amostra.

## Cor lógica e probe Duststorm anterior

- `SetColorBrick`/`ChangeColorByNBrick` têm 13 asserções baseadas nos testes originais; a suíte tem 94 testes em debug/release. Não há shader nem `COLOR_TOUCHES_COLOR`.
- Duststorm release: **354 bricks/417 passos/30 frames**, 28 AABB, 191 condições, um fresh-start/um resume, **5 entradas sem suporte** e zero erros. Carga 250,315 ms; execução 10,598 ms. A carga é uma amostra isolada e não demonstra regressão.

## Rotation styles e probe Duststorm anterior

- Três fixtures reais de direção passam 2/2 asserções cada; a suíte tem 94 testes em debug/release. PhysicsLook não entra nessa alegação.
- A troca dinâmica entre left-right/none/all-around faz sete asserções; a hitbox usa rotação apenas em all-around, sem alterar `MOTION_DIRECTION`.
- Duststorm release: **345 bricks/417 passos/30 frames**, 28 AABB, 191 condições, um fresh-start/um resume, **6 entradas sem suporte** e zero erros. Carga 93,489 ms; execução 10,748 ms. É mudança funcional, não ganho de FPS.

## `GoTo`/`PointTo` e probe Duststorm

- As cinco regressões sintéticas seguem `PointToActionTest`, `GoToTouchPositionActionTest`, `GoToRandomPositionActionTest` e `GoToOtherSpritePositionActionTest`; nenhum dos 247 `.catrobat` upstream contém esses dois bricks.
- O random usa `sample as f32 * (extent+1) - extent/2`, com divisão inteira e limites [-240,241]/[-400,401] em 480×800. A semente garante reprodução Rust, não igualdade com `Math.random()`.
- `testPointInDirectionDegrees` real: 2/2 asserções, cinco bricks/cinco passos/quatro frames; carga 64,154 ms e execução 0,147 ms na medição única release.
- Duststorm release após os novos bricks: **341 bricks/417 passos/30 frames**, 28 AABB, 191 condições, um fresh-start/um resume, dez entradas sem suporte e zero erros. Carga 92,128 ms; execução 10,382 ms. A mudança funcional não é alegação de ganho de desempenho.

## Projeto real `pvz picnic demo.catrobat`

- Comando: `./target/release/project.exe "C:/Users/Gilvania/Downloads/pvz picnic demo.catrobat" 1-1`.
- Loader: 9 cenas, 186 sprites, 1.053 scripts e 6.152 bricks achatados; a cena `1-1` tem 18 sprites, 90 scripts e 576 bricks.
- Três execuções release quentes: medianas de **118,938 ms de carga** e **56,409 ms de scheduler**.
- Resultado determinístico: 1.969 bricks executados, 6.878 passos, 1.000 frames, 11.868 avaliações condicionais, **11.826 avaliações AABB e zero contatos**, 7 clones criados/ativos e 4 scripts de clone.
- Em `1-8`: medianas de 119,260 ms de carga e 85,521 ms de scheduler; 1.971 bricks, 17.882 avaliações AABB, zero contatos, 6 clones criados, 5 ativos e 1 excluído.
- Cada fórmula percorre as instâncias da definição em O(n); o AABB broad phase usa diretamente a instância em O(1). Apenas overlaps avançam para arestas/contenção poligonal e eventual decode lazy. `collision_evaluations` e `collision_hits` tornam a cobertura observável.
- O contato positivo é validado por `testCloneTouchesOtherCloneOfSameObject`: dois clones e 1/1 asserção com grande borda transparente. Zero contatos no PVZ não significa colisão ausente.
- `COLLIDES_WITH_FINGER` é zero/injetável e estático; o menu não gera mais erro de sensor por frame. O loader cacheia dimensões por asset e lê 64 KiB antes do fallback completo.
- Texto/áudio agora executam: `1-1` tem dois overlays e MP3 de 180,408 s; `1-8` tem um overlay, OGG não bloqueante e MP3 de 180,312 s. Menu e todas as fases não mostram erros/bricks sem suporte.
- A espera de aproximadamente 180 s suspende a tarefa da música e reduz os bricks repetidos; menu termina com sucesso, enquanto as fases atingem 1.000 frames. O jogo **não** está completo e overlays/eventos de som são lógicos, não rendering/áudio físico.
- Isso mede loader e scheduler headless, não FPS, rendering, áudio ou comparação com o APK.

## Toque e transição no PVZ

- `project <arquivo> menu button`: 1 tap e 1 transição para `1-1`; 1.994 bricks, 6.896 passos e 11.802 avaliações AABB, incluindo o menu.
- `project <arquivo> menu "button (9)"`: 1 tap e 1 transição para `1-8`; 2.012 bricks, 5.627 passos e 17.846 avaliações AABB, incluindo o menu.
- `with_tap` entrega no frame 1; `with_tap_at(frame, sprite)` mantém eventos futuros vivos mesmo sem tarefas ativas. Entrada externa é entregue após o frame, sem interromper o primeiro brick da cena.
- `SceneStartBrick` recria `SchedulerState`, estados, clones, overlays e eventos pendentes. Globais/timer continuam; dados locais originais têm backup por cena e são restaurados ao retornar.
- `with_tap_at_position(frame,x,y)` escolhe o sprite visível superior com `WhenScript`; decoração sem listener é atravessada. `with_pointer_up(frame)` limpa o dedo, e a troca de cena também o libera.
- `FINGER_X/Y` e `COLLIDES_WITH_FINGER` usam `input_revision`; condições reavaliam somente quando o input muda, sem polling permanente. O sensor de dedo expande a AABB em 50 unidades, com borda inclusiva.
- Não há cobertura alfa por pixel nem integração direta com eventos Android; multitouch/drag são simulados headless. Os resultados continuam atingindo o limite de frames da fase.

## `SceneTransition` e backup de cena

- `SceneTransition` salva `RuntimeScene`, estados, tarefas/pc/waits/loops, gatilhos, clones, overlays, broadcasts e dados locais. Com backup no destino, retoma sem reiniciar `StartScript`; sem backup, faz fresh-start. `SceneStart` sempre descarta o backup visual do destino.
- No resume, gatilhos ficam pendentes uma vez para enxergar globais alteradas em outra cena, e overlays recalculam o texto com os valores atuais. Timer e inputs futuros continuam globais; o dedo é liberado na troca.
- Regressão sintética: um fresh-start/um resume, seis asserções, clone ativo, look 2/tamanho 30/x 40, `starts=1`, condição disparada pela global da outra cena e overlay atualizado para `resumed`.
- Duststorm real: `Capítulo 1-1 → pause → Capítulo 1-1`, um fresh-start/um resume; após hulls/materiais executa 359 bricks, 417 passos, 28 avaliações AABB e 191 condições em 30 frames; carga 114,232 ms e execução 18,440 ms, com dois corpos/nove passos físicos e backup restaurando gravidade zero/velocidade zero.
- O probe Duststorm atual não reporta bricks sem suporte e nenhum erro após Rapier; continua sem ser benchmark de jogo completo nem FPS. Snapshots copiam estado proporcional à cena e ainda não foram medidos em escala; som/câmera não fazem parte do backup lógico; física recria tipos/posições, mas não velocidades/contatos.

## Declarações de variáveis e listas

- `UserDataDeclarations` guarda nomes, não valores serializados: `UserVariable.value` e `UserList.list` são transientes e o reset original zera/limpa. O runner inicializa globais e locais antes dos bricks, sem sobrescrever valores posteriores.
- A regressão XML cobre referência global e declarações locais; a regressão do scheduler faz quatro asserções de variáveis/listas usadas apenas em fórmulas. Texto direto foi incluído após os fixtures de clones detectarem o formato.
- Na etapa de declarações, o probe Duststorm conservou 310 bricks/417 passos e eliminou `Tem agua`; carga final 94,232 ms e execução 9,724 ms. A mudança funcional não deve ser vendida como otimização.

## Multitouch e drag

- `TouchPoint` preserva posição/estado histórico 1-based, enquanto `active_pointers` mapeia IDs Android para entradas históricas. `MULTI_FINGER_X/Y` retorna posição mesmo após release; `MULTI_FINGER_TOUCHED` reflete o estado atual.
- `LAST_FINGER_INDEX` conta o histórico, `NUMBER_CURRENT_TOUCHES` conta ativos, `INDEX_CURRENT_TOUCH` segue a ordem dos IDs e `FINGER_X/Y` usa o último toque histórico. `COLLIDES_WITH_FINGER` aceita qualquer dedo ativo com margem 50.
- APIs: `with_pointer_down_at`, `with_pointer_move_at` e `with_pointer_up_at`; o CLI aceita `@frame,pointer,x,y`, `>frame,pointer,x,y` e `^frame,pointer`. O formato antigo de um dedo continua válido.
- As quatro funções são não-determinísticas para impedir constant folding com contexto vazio, mas `ConditionDependencies` as classifica como input-driven. O teste otimizado do núcleo e as 13+13 asserções do runtime cobrem esse pitfall.
- Na etapa de multitouch, o probe Duststorm de dois dedos manteve 310 bricks/417 passos e subiu de 191 para 199 condições pelos eventos adicionais; isso é evidência funcional, não comparação de otimização. A redução em relação às antigas 296 condições também mistura suporte novo e mudança de execução.

## PVZ: navegação real por coordenadas

- `menu → levels → button → 1-1`: dois acertos, uma transição; 1.937 bricks, 6.714 passos, 11.454 avaliações AABB e 11.572 condições. Tempo de execução do probe: 58,547 ms; carga: 120,425 ms.
- `menu → levels → button (9) → 1-8`: dois acertos, uma transição; 1.993 bricks, 5.548 passos, 17.324 avaliações AABB e 18.454 condições. Tempo de execução: 88,089 ms; carga: 121,017 ms.
- O clique no botão oculto e o ponto externo têm zero acertos/transições, terminam no frame 20 e não atingem limite. Os contadores dos caminhos legítimos incluem a navegação e não são comparáveis ao tap direto que ignora visibilidade.
- A regressão com dois botões sobrepostos e uma decoração superior prova pass-through e quatro avaliações de condição para dois taps e um release, em vez de avaliação a cada frame.

## Diagnóstico do empate 18×18

- Variação controlada do `WaitBrick`: 0,75 s produziu 9/9; 1,5 s produziu 18/18; 3,0 s produziu 36/36. A escala é linear e não mostra saturação.
- Três execuções release do caso de 1,5 s levaram cerca de 9–10 ms após aquecimento para 97 frames virtuais, não 1,5 s de relógio.
- No Java, `RepeatAction` exige `currentTime >= 0,02` para reiniciar o corpo; `LoopUtil` habilita esse atraso no teste porque ele contém `TurnLeftBrick`. É um atraso semântico do loop, não um limitador de FPS do aparelho.
- No runner Rust, uma ação por tarefa/frame virtual e o reinício cooperativo de broadcasts deixam os dois caminhos na mesma cadência. O resultado é artefato de scheduling incompatível, não evidência de gargalo de CPU.
- Este diagnóstico não mede clones nem prova que não existam outros gargalos. Em release, `testSetAddVar`, `testFloatingPointArithmetic`, `testIfElse`, `testRepeat`, `testRepeatUntil` e `testWait` passaram em todas as suas 22 asserções somadas.

## Project Double: dependências, snapshot e polígonos

- Projeto externo: `C:/Users/Gilvania/Downloads/Project_ Double 2.5.newtrobat`, cena `Survival`, 600 frames, mesma semente e limite de 5.000.000 passos.
- Antes: **1597,220 ms**; depois: **613,845 ms**, uma redução de **61,57% / 2,60×** no scheduler headless. Os dois runs executaram exatamente 54.391 bricks, 59.109 passos, 38.929 colisões, 36.308 condições e dois clones, sem alterar esses contadores.
- A avaliação deixou de clonar todas as variáveis/listas e passou a copiar somente as variáveis referenciadas. Listas internas usam `Rc<Vec<Value>>` com `Rc::make_mut` nas mutações; clones e backups compartilham até a primeira escrita, enquanto `RunReport` continua com valores possuídos.
- A ponte Android usa `visual_frame_snapshot`, sem clonar dados globais nem o mundo físico por frame. Polígonos transformados têm cache por revisão de cena, instância, look e estado geométrico completo; qualquer mudança de posição/direção/tamanho/look invalida a entrada.
- `collides_with` coleta candidatos por índice em vez de clonar `RuntimeScene` por fórmula. O cache não altera regras de dano, imunidade ou ordem de scripts do projeto.
- Workspace completo passou em debug e release após as mudanças. O benchmark mede apenas o scheduler no host Windows, não FPS nem o ganho final no APK/renderer Android.
