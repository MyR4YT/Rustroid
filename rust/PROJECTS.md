# Projetos Catrobat reais verificados

Os fixtures de teste foram copiados sem alterações de `catroid/src/androidTest/assets` para `crates/catroid-project/tests/fixtures`. O PVZ permanece externo, em `C:/Users/Gilvania/Downloads/pvz picnic demo.catrobat`.

## `testSetAddVar.catrobat`

- Formato atual, linguagem 1.12.
- 2 sprites, 1 script e 19 bricks.
- Release: 19 bricks executados, **9/9 asserções aprovadas**, `FinishStageBrick` alcançado, nenhum erro ou brick sem suporte.
- Cobre referências de variáveis globais, atribuição, soma/subtração, zero, booleanos e texto.

## `testFloatingPointArithmetic.catrobat`

- Linguagem 0.99999991, 1 sprite, 1 script e 6 bricks.
- Antes do modo estrito: 0/4 asserções, com erros como `1.2000000000000002`.
- Depois de `Decimal128`: **4/4 asserções aprovadas** em debug e release, 6 bricks executados.
- `NoteBrick` é tratado corretamente como comentário sem ação.

## `testIfElse.catrobat`

- Formato atual 1.09; 28 bricks depois do achatamento das seis ramificações aninhadas e seus marcadores.
- Release: **6/6 asserções aprovadas**, sem erros ou bricks sem suporte.
- Cobre verdadeiro, falso e `SQRT(-1)`; condição NaN não executa nenhum ramo.

## `testRepeat.catrobat`

- Formato atual 1.12; 6 bricks após achatar o corpo do loop.
- Release: 204 passos e 203 frames virtuais, **1/1 asserção**, contador final 100.

## `testRepeatUntil.catrobat`

- Formato atual 1.12; 6 bricks após achatar o corpo do loop.
- Release: 204 passos e 203 frames virtuais, **1/1 asserção**, contador final 100.

## `testWait.catrobat`

- Linguagem 0.999999999; 6 bricks.
- Duas esperas de um segundo e `ResetTimerBrick` entre elas.
- Release: 126 passos e 125 frames virtuais, **1/1 asserção** na faixa 0,9–1,1 s.

## `All_Bricks.catrobat`

- Formato legado 0.92 convertido para uma cena.
- 3 sprites, 3 scripts e **47 bricks** carregados.
- O teste verifica carregamento e preservação dos elementos, não execução completa.
- O runner informa individualmente os bricks ainda não suportados.

## `testBroadcastBrickStage.catrobat`

- Formato atual 0.99995; 1 sprite, 2 scripts e 3 bricks.
- Release: 3 bricks em 4 passos e 1 frame, **1/1 asserção**, um broadcast e um receptor iniciado.
- O receptor valida a variável e alcança `FinishStageBrick`, sem erros ou limite.

## `testMultipleBroadcastReceivers.catrobat`

- Formato atual 0.99995; 4 sprites, 4 scripts e 15 bricks.
- Release: 72 bricks em 106 passos e 33 frames, **2/2 asserções**, dois broadcasts e seis receptores iniciados.
- Cobre broadcast simples, `BroadcastWaitBrick`, três receptores, condições e espera de 0,1 s; o remetente só conclui depois dos receptores.

## `testIfOnEdgeBounceOnceRegression.catrobat`

- Formato atual 0.99999; 2 sprites, 1 script e 4 bricks.
- Release: 4 bricks em 4 passos e 3 frames, **1/1 asserção** e um bounce.
- Verifica também o alias legado `OBJECT_ROTATION` para `MOTION_DIRECTION`.

## `testWhenStartAsCloneSingle.catrobat`

- Formato atual 0.99995; 2 sprites, 2 scripts e 5 bricks.
- Release: 7 bricks em 8 passos e 5 frames, **1/1 asserção**, um clone ativo e um `WhenClonedScript` iniciado.
- O nome `My actor or object-c1` e a definição compartilhada são verificados.

## `testDeleteCloneInParentSpriteDoesNothing.catrobat`

- Formato atual 0.99995; 2 sprites, 2 scripts e 7 bricks.
- Release: 8 bricks em 12 passos e 7 frames, **1/1 asserção**, um clone ativo e dois receptores de broadcast.
- Excluir no original é no-op; original e clone respondem, totalizando 2 como esperado.

## Clones: quatro fixtures oficiais adicionais

- `testCloneBroadcastListenerSameSprite.catrobat`: **1/1 asserção**, um clone ativo e dois receptores de broadcast; original e clone respondem.
- `testCloneSameLookAsClonerRegression.catrobat`: **1/1 asserção**, um clone ativo e um `WhenClonedScript`; o clone mantém o look do cloner.
- `testCloneBroadcastListenerOtherSprite.catrobat`: **1/1 asserção**, um clone ativo e dois receptores. Antes de portar `objectToClone`, o valor era 1 em vez de 2 porque o executor clonava a si mesmo; agora o template correto é resolvido pelo nome.
- `testCloneTouchesOtherCloneOfSameObject.catrobat`: **1/1 asserção**, dois clones ativos e contato AABB positivo mesmo com grande borda transparente; valida que não há SAT nem recorte por pixels.
- Os três primeiros casos estão em `projetos_reais_de_clones_com_alvo_e_listeners_passam`; a colisão tem teste próprio, `colisao_aabb_cobre_outro_clone_e_borda_transparente`. Todos passam em debug e release.

## `pvz picnic demo.catrobat`

- Projeto real externo, linguagem 1.14: **9 cenas, 186 sprites, 1.053 scripts e 6.152 bricks achatados**.
- Referências modernas `<object reference=".../objectToClone">` herdam scripts e looks da definição, com o caminho ancestral real preservado para referências internas.
- Cena `1-1`: 18 sprites, 90 scripts e 576 bricks; em release executa 1.969 bricks, 6.878 passos, 1.000 frames e 11.868 avaliações condicionais.
- Cria 7 clones, mantém 7 ativos e inicia 4 scripts de clone. Brilho e mudança de transparência executam; toque headless vale zero e é injetável.
- AABB é avaliado **11.826 vezes**, sem contatos nesse intervalo; isso confirma o caminho de execução, enquanto o fixture oficial acima confirma contato positivo.
- Medianas de três execuções quentes: **118,938 ms de carga** e **56,409 ms de scheduler**.
- Cena `1-8`: 1.971 bricks, 5.587 passos, 1.000 frames, **17.882 avaliações AABB**, 6 clones criados, 5 ativos e 1 excluído; medianas de **119,260 ms de carga** e **85,521 ms de scheduler**.
- `1-1` tem overlays `timer="15"` e `sun="50"`; a espera `05 Battle 1` mede **180,408 s**. `1-8` tem `timer="15"`, OGG `awooga` não bloqueante e espera `minigame` de **180,312 s**.
- As oito esperas MP3 foram resolvidas: `05 Battle 1` e `minigame (1)` medem 180,408 s; `minigame` mede 180,312 s. A espera suspende a tarefa da música e reduz a execução repetida dos loops em relação ao caminho antigo que pulava o brick.
- Menu e todas as fases não apresentam erros nem bricks sem suporte; o menu termina com `sucesso=true`. As fases continuam com `sucesso=false` por atingir 1.000 frames, e texto/som continuam lógicos, sem renderização ou reprodução audível.

## PVZ: toque e transição real pelo menu

- Comando: `project <arquivo> menu button` usa `with_tap` no sprite `button`; o resultado é `cena_atual=1-1`, `toques=1`, `transições=1`, caminho `["1-1"]`.
- Esse caminho executa 1.994 bricks e 6.896 passos, com 11.802 avaliações AABB, 28 eventos iniciados, dois overlays e MP3 de 180,408 s. Os contadores incluem o trabalho do menu e não devem ser comparados diretamente com a abertura da fase.
- Com `button (9)`, o resultado é `cena_atual=1-8`, um tap e uma transição; 2.012 bricks, 5.627 passos, 17.846 avaliações AABB, 47 eventos e MP3 de 180,312 s.
- Ambos terminam sem erros/bricks sem suporte e atingem o limite de 1.000 frames da fase. O tap é injetado por nome, sem alegar coordenadas ou hit-testing de ponteiro.
- A regressão sintética `menu → game → menu` prova que variáveis locais ficam separadas por cena, o valor da cena original é restaurado e overlays/tarefas/eventos antigos são limpos.

## PVZ: caminho legítimo por coordenadas

- `levels` fica visível em `(-446,124)` e seu `WhenScript` muda `menu` para 2. Os botões de fase só ficam visíveis depois disso; clicar `button` no frame 20 sem abrir a seleção produz zero acertos e nenhuma transição.
- Para `1-1`: `@20,-446,124 ^25 @30,-960,255`. O relatório é `alvos=[levels, button]`, dois taps XY/dois acertos, uma transição e ponteiro `None` após o fresh-start.
- Esse caminho executa 1.937 bricks/6.714 passos, 11.454 avaliações AABB e 11.572 condições; cria sete clones, mantém sete ativos, mostra dois overlays e registra dois sons, um com espera de 180,408 s.
- Para `1-8`: `@20,-446,124 ^25 @30,-306,45`. Os alvos são `levels` e `button (9)`; 1.993 bricks/5.548 passos, 17.324 avaliações AABB e 18.454 condições, seis clones criados/cinco ativos/um excluído, um overlay e três sons, um com espera de 180,312 s.
- As duas fases atingem 1.000 frames sem erros/bricks sem suporte; isso não representa vitória nem `sucesso=true`. Um ponto `(5000,5000)` e o botão ainda oculto terminam no menu com zero acertos/transições e sem limite.
- `pvz_menu_real_abre_fases_com_toques_por_coordenadas` cobre os dois caminhos no projeto externo. O teste usa o arquivo de Downloads ou `CATROID_PVZ_PROJECT`; se o ZIP não existir, informa e retorna sem fingir validação.

## Duststorm: pause e retomada real

- Projeto externo: ZIP original `Duststorm v1.1.9_build3 (cap2test).newtrobat (1).zip` em Downloads, com 900 entradas e 64.831.292 bytes. O caminho pode ser substituído por `CATROID_DUSTSTORM_PROJECT`.
- Sequência: começar em `Capítulo 1-1`, tocar `(0,292)` no frame 10 para a condição de dedo do sprite `pause`, soltar no 12 e acionar `#20,botoes (1)`.
- Resultado: `Capítulo 1-1 → pause → Capítulo 1-1`, duas transições, **um fresh-start e uma retomada**, `MapaAtual=0.5` e ponteiro liberado. O tap de pause ativa `WhenConditionScript`; por não ser `WhenScript`, `acertos_xy=0` não impede a condição.
- Em 30 frames, após hulls/materiais: **359 bricks**, 417 passos, 28 avaliações AABB, 191 condições, dois broadcasts e 17 eventos iniciados. Carga 114,232 ms; execução 18,440 ms; dois corpos e nove passos físicos. O backup restaura `gravidade=(0,0)` e `player.vy=0`; a carga é uma amostra isolada.
- O limite de 30 frames é intencional e `sucesso=false` permanece, mas **nenhum brick sem suporte foi reportado nesse caminho**; velocidades físicas ainda não fazem parte dos backups de cena.
- O sidecar coleta nomes globais e por `(cena,sprite)` com referências XStream. O reset começa em zero/lista vazia e aceita `<name>`, nome descendente e texto direto; os quatro fixtures de clones que usam `<userVariable>nome</userVariable>` permanecem válidos.
- Duas regressões cobrem referências globais/locais e quatro asserções de variáveis/listas usadas apenas em fórmulas. O probe da etapa de declarações manteve 310 bricks/417 passos; a etapa posterior de GoTo/PointTo elevou o mesmo caminho para 341 bricks, sem alterar suas 417 etapas de scheduler.
- Na etapa de multitouch, o probe com dois dedos: `@9,1,30,40`, `>10,1,35,45` e releases mantiveram o mesmo caminho e os mesmos 310 bricks/417 passos, com 199 condições, dois taps XY, `último_dedo=2` e zero toques ativos no fim. Carga 99,711 ms; execução 10,178 ms.
- As regressões de núcleo/runtime fazem 13+13 asserções de histórico, drag, posições após release, contagens e índices. Funções multitouch são não-determinísticas para impedir constant folding, mas usam `input_revision` no scheduler.
- `duststorm_real_pausa_e_retoma_capitulo_por_backup` cobre esse caminho quando o ZIP externo existe. A regressão sintética separada prova continuação de `pc`, clone/look/posição preservados, global alterada durante a pausa e overlay atualizado no retorno.

## Física Rapier2D: hulls, materiais e bordas

- Motor `rapier2d 0.36.1`, `std` + `block-solver` + `enhanced-determinism`, timestep fixo de 1/60 s e escala original `PhysicsWorld.RATIO=10` UI/m. Pipeline/buffers são reutilizados entre frames.
- `testSetGravityForAllActorsAndObjects.catrobat`: **4/4 asserções**, dois corpos dinâmicos, gravidade zero/−10 e `OBJECT_Y_VELOCITY` real.
- `testXYVelocityWithGravity.catrobat`: **1/1 asserção**, velocidade `(−20,10)` e gravidade `(3,16,−3)`, posição final arredondada **`x=-6, y=1`**. Uma divergência inicial de escala foi corrigida de 100 para 10 UI/m, sem alterar o esperado.
- `testSetMassAndBounceOfObject.catrobat`: **1/1 asserção**, nove corpos, 56 passos, 57 frames e 12 bounces. `SetMassBrick`, paredes de 5 UI e `WhenBounceOffScript` executam; `SetBounceBrick`/`SetFrictionBrick` têm cobertura direta, sem fixture `.catrobat` upstream.
- Hulls convexos por pixels alfa usam redução máxima 512 e cache por asset apenas em sprites com `SetPhysicsObjectTypeBrick`; PNGs de tela inteira viram formas de ~26×26 com offset. Looks transparentes não criam colisor.
- Testes diretos: dynamic/fixed/none, repetição determinística, CCD a 200 m/s, sleeping, materiais após resize/tipo, transparência e evento de borda adiado um passo até `vy>0`.
- `testPhysicalDirectionWithRotation`, `NoRotation` e `LeftRightRotation`: **2/2 cada**, com pares `45/45`, `45/90` e `45/-90`. Com velocidade não nula, `MOTION_DIRECTION=90°−atan2(vy,vx)`; left-right preserva o flip lógico.
- FIXED/NONE usam `KinematicVelocityBased`: `(20,20)` permanece após seis passos e move o corpo; posições são sincronizadas sem apagar velocidade. Apenas dynamic sobrescreve `state.direction` pelo ângulo do corpo.
- `TurnLeftSpeedBrick` usa `+graus/s`, right usa `-graus/s`; texto inválido/NaN preserva o valor anterior e fórmula ausente zera. O teste com dois sprites calcula o deslocamento por todos os passos ativos: configurações imediatas são encadeadas e a velocidade participa desde o primeiro passo.
- `physics/testRotationStyles`: **12/12 asserções** na CLI, cinco bounces no sprite principal e dois corpos. `NONE`/`LEFT_RIGHT` bloqueiam torque de contato; `ALL_AROUND` desbloqueia. O primeiro bounce termina com `vx=-600, vy=0`. Velocidade angular explícita continua permitida.
- `physics_bench 1,10,100,1000`, 120 passos e três amostras: com quatro subpassos TGS, 0,329 / 0,717 / 4,171 / **38,355 ms**; com oito, 0,401 / 0,839 / 4,581 / **48,010 ms**. O caso 1000 custa 0,400 µs por corpo-passo, aumento de 25,17%, sem NaN/tunneling. Sleeping ainda era zero nessa pilha de dois segundos; a funcionalidade é provada pelo teste dedicado.
- O clone benchmark permaneceu válido em 11,781 ms para 1.000 clones, e o caminho sem física evita montar relatório de velocidades por frame.
- O Duststorm executa **359 bricks/417 passos** e não reporta bricks sem suporte no caminho de 30 frames. Isso não significa física completa nem todas as cenas validadas.
- `testWhenYouBounceOff.catrobat`: **7/7 asserções**, 79 bricks, 89 passos e 65 frames. Dois pares terminam em Stopped nos passos 52/61; quatro eventos direcionais e seis listeners iniciados. `NONE` mantém as duas flags falsas.
- `testWhenYouBounceOffAClone.catrobat`: **1/1 asserção**, 73 bricks, 157 passos e 62 frames. Três clones, dez pares, 46 eventos incluindo aliases original↔clone e 31 listeners iniciados.
- O índice `targeted_bounces` usa `(ouvinte,alvo)` e o genérico usa o sprite que bateu; contatos múltiplos são contados até o último Stopped, sem confundir `collision_hits` AABB com `physics_sprite_contacts` Rapier.
- Formas côncavas usam runs alfa mesclados, até 256 retângulos e V-HACD em um compound; acima disso, hull convexo é fallback. Uma máscara em U gera três retângulos e múltiplas partes após resize.
- Joints revolute/fixed calculam anchors locais e passam em pêndulo/solda/remoção; são API do motor, não bricks Catroid. Definições usam nomes/anchors UI e são recriadas após reset, inclusive no snapshot do scheduler.
- Backups restauram gravidade, materiais, joints e velocidades lineares/angulares após recriar corpos/formas. O teste de cena adultera/apaga esses dados e exige `(4;0,35;0,65)`, uma fixed joint e `12/-34/45°`; o pêndulo também é refeito após reset. Contatos ativos, sleep e ilhas não são snapshot.
- Sete fixtures de glide/velocidade passam: `testCollisionWithGlideToBrick`, `testGlideToSpeedRangeAndDuration`, `testGlidingInPhysicalBouncingObject`, `testGravityAndGliding`, `testSynchronousGlideToBricks`, `testVelocityWhileGliding` e `testXYVelocity`. Cobrem corpo criado sob demanda sem tipo prévio, duração/metade do glide, restauração de bounce, gravidade com resultado arredondado 659, sincronização, velocidades durante o movimento e colisão sem empurrar o dynamic.
- O glide suspende o corpo e guarda tipo, velocidades e gravidade. No Rapier, o collider fica sensor durante o movimento para evitar despenetração artificial do teleport kinematic; um teste direto comprova contato ativo, evento ao separar e `x=0` no dynamic. O sensor e os grupos são restaurados ao terminar/recriar shapes.
- Oito subpassos TGS (`num_solver_iterations=8`) são necessários para a gravidade do fixture; `num_internal_pgs_iterations` não altera a integração temporal. O modo temporal com delta inicial e encadeamento de ações imediatas é ativado somente em projetos com bricks de física, preservando os 72 bricks/33 frames do broadcast não físico.
- `testTouchesActorOrObjectWithRotation.catrobat` fecha o inventário 11/11 de `catrobatTests/physics`: **1/1 asserção**, `rotation=70`, `TapAtBrick` e `WhenTouchDownScript` sem bricks sem suporte. O AABB é apenas broad phase; retângulos alfa transformados executam arestas e contenção ímpar, preservando o buraco de formas côncavas.
- O carregamento visual é lazy por `(cena,sprite,look)`, com `Arc<CollisionAsset>` compartilhado entre clones. O teste PVZ caiu de **4,22 s** com carga antecipada para **0,66 s**; no caminho `menu → 1-1`, `load_catrobat` mede 163,607 ms e o scheduler/hidratação 132,832 ms. A narrow phase só decodifica quando há sobreposição AABB.
- `Sprite.resetSprite` é reproduzido pela lista de recursos `PHYSICS`: as nove classes de brick e `WhenBounceOffScript` criam `PhysicsObject` inclusive em `NONE`; glide genérico não cria Rapier. Clones copiam tipo, massa/atrito/restituição e velocidades linear/angular; regressão direta cobre `(4;0,35;0,65)`, `(12;-34)` e `45°/s`.
- Hangup cobre alpha zero, look oculto, `activeArea=(3W;2H)` e glide; non-colliding exclui glide. Os backups coexistem sem reativar velocidade ao terminar um glide oculto e são preservados em snapshots junto dos tipos de corpo. Testes cobrem visibilidade, área, restauração e resume.
- `IfOnEdgeBouncePhysicsAction` usa AABB da forma na posição atual do corpo, área de overlap 90%, offsets por eixo, threshold 10, gravidade e `movedByStepsBrick` com segundo reposicionamento/evento. Contatos dynamic só emitem com o eixo armado; o teste cobre `x=-190`, threshold baixo sem armar e flip em `ALL_AROUND` apenas por steps.
- Limite restante: paridade completa de PhysicsLook, mais tipos de joints e preservação de contatos/sleep/ilhas; não há alegação de paridade total ou benchmark contra o APK.

## StopSound e ordenação por z-index

- Nenhum dos 247 `.catrobat` upstream contém `StopSoundBrick` ou `GoNStepsBackBrick`; `StopSoundActionTest` e `GoNStepsBackActionTest` são os oráculos.
- `StopSoundBrick` registra `SoundStopEvent` com sprite, nome e arquivo somente quando o som existe no sprite; o núcleo mantém play/stop como eventos lógicos, agora com `file_name` também em `SoundEvent`; o `catroid-player` consome esses eventos com Rodio e reproduz MP3/OGG/WAV reais. O teste toca dois arquivos e para apenas `first.mp3`.
- `GoNStepsBackBrick` usa background 0, duas camadas virtuais e primeiro sprite real 3; passos truncam para inteiro, positivos clampam em 3 e overflow negativo chama o caminho de frente. Os vizinhos são deslocados sem reordenar os índices das tarefas.
- Oito projetos de limites cobrem ±1/±1,9, `i32::MIN/MAX`, texto inválido e NaN; fórmula ausente é no-op. Outro teste produz taps `front → back` após um passo para trás e confirma z 4→3/3→4.
- Clones entram no topo; excluir clones remove o estado e compacta índices superiores. O hit-test escolhe o maior z apenas entre listeners atingidos e mantém pass-through de decoração.
- O probe Duststorm executa **356 bricks/417 passos**, com apenas três bricks de física sem suporte e zero erros.

## Cor absoluta e incremental

- `SetColorBrick` e `ChangeColorByNBrick` usam as ações `SetColorActionTest`/`ChangeColorByNActionTest` como oráculo; não há `.catrobat` upstream com ChangeColor.
- Uma regressão faz **13 asserções**: 100, 1000→0, -1→199, +1→0, -1→199, texto inválido/NaN como no-op, fórmula ausente Set=0 e Change=+25, e ClearGraphicEffect→0.
- A matiz é estado lógico `OBJECT_COLOR`, com casts `Float` e wrap 0–200; não há shader nem renderização. `ClearGraphicEffectBrick` agora também reseta cor como o original.
- `testColorTouchesColorSetColor.catrobat` não foi incorporado como sucesso: suas três asserções usam `COLOR_TOUCHES_COLOR`, outro subsistema que envolve comparação de cores/pixels.
- O probe Duststorm passou de 345 para **354 bricks**, com cinco entradas sem suporte e zero erros; o caminho real executou nove bricks adicionais de cor.

## Rotation styles: três fixtures oficiais

- `testDirectionLeftRightRotation.catrobat`: **2/2 asserções**, movimento -45° e look -90°.
- `testDirectionNoRotation.catrobat`: **2/2 asserções**, movimento 45° e look 90°.
- `testDirectionWithRotation.catrobat`: **2/2 asserções**, movimento/look 45°.
- Antes da implementação, os três marcavam `SetRotationStyleBrick` sem suporte e os dois primeiros falhavam uma asserção; agora todos terminam com `sucesso=true`.
- O campo XML é `<selection>`, não `spinnerSelection`. O estado deriva flip pelo sinal da direção, preserva `MOTION_DIRECTION`, calcula `LOOK_DIRECTION` e zera a rotação da hitbox em left-right/none.
- Uma regressão sintética cobre +45° e -45° em left-right e mudanças posteriores para none/all-around com sete asserções; outra verifica hitbox 100×50 versus diagonal. Os três `testPhysicalDirection*` passam 2/2 com direção por velocidade e flip; `physics/testRotationStyles` também passa com fixed rotation atualizado ao mudar o estilo; velocidade angular explícita não foi bloqueada artificialmente.
- O probe Duststorm passou de 341 para **345 bricks**, reduziu as entradas sem suporte de 10 para **6** e manteve 417 passos, um fresh-start/um resume e o limite de 30 frames.

## `GoTo`/`PointTo` e direção

- A varredura de **247 `.catrobat`** no upstream não encontrou `GoToBrick` nem `PointToBrick`; não há fixture real a reivindicar para esses dois bricks.
- Cinco regressões novas cobrem parsing de `destinationSprite`/`pointedObject` e spinner 80/81/82, `Float` do random, touch histórico após release, cópia de posição, reprodução por semente, oito direções, mesmo ponto e alvos nulos/ausentes.
- `PointTo` usa os mesmos resultados do `PointToActionTest.java`: 90/45/0/-45/-90/-135/180/135°, e 90° quando ambos ocupam o mesmo ponto. A direção 225° do quadrante esquerdo/abaixo é normalizada para -135° pelo setter lógico.
- `testPointInDirectionDegrees.catrobat` foi copiado do upstream e passa **2/2 asserções**, cinco bricks, cinco passos e quatro frames, terminando em 45° com `sucesso=true`.
- O probe Duststorm passou de 310 para **341 bricks** com 417 passos e reduziu as entradas sem suporte de 15 para **10**, mantendo um fresh-start/um resume e o limite intencional de 30 frames.

## Mutações de listas: quatro fixtures oficiais

- `testInsertIntoList.catrobat`: **28/28 asserções**, incluindo igualdade de listas completas.
- `testDeleteItemOfUserList.catrobat`: **9/9 asserções**, com índices fora da faixa e lista vazia.
- `testReplaceItemInList.catrobat`: **1/1 asserção** de lista completa após substituições válidas/inválidas.
- `testDeleteAllElementsFromList.catrobat`: **2/2 asserções**, com clear e lista final vazia.
- Todos terminam sem erros/bricks sem suporte. O runner reproduz índice 1-based, truncamento, NaN inválido, insert no limite e delete/replace fora da faixa como no-op; `AssertUserListsBrick` resolve os bindings em `userDataList`.
- Uma regressão adicional cobre `AddItem` com booleanos e prova a lista final `[replaced,true,false,plain]`. Para isso, o folding preserva raízes booleanas; números literais `1/0` continuam números, e fórmulas booleanas ainda avaliam para `1.0/0.0` fora desse brick.

## `testBroadcastSpeed.catrobat`

- Formato atual 0.99995; 3 sprites, 4 scripts e 23 bricks.
- O `formulaMap` das duas condições é carregado corretamente e há teste automatizado para isso.
- Release: 198 bricks, 290 passos, 97 frames, 20 broadcasts e quatro avaliações condicionais.
- **Benchmark temporal ainda falha:** Fast=18 e Slow=18, sem o fator 2 exigido pela asserção. Não é contado como sucesso nem usado para afirmar ganho de FPS.

## `Pong_Starter.catrobat`

- Formato legado 0.9 convertido para uma cena.
- 3 sprites, 6 scripts e **33 bricks** carregados.
- O scheduler executa **4.002 bricks em 4.004 passos e 1.000 frames**, parando no limite configurado e registrando **três bounces**.
- Não há erros nem bricks sem suporte; os três looks têm dimensões reais extraídas dos arquivos de imagem do ZIP.
- `X_INCLINATION` tem valor padrão zero e pode ser injetado; loops, condicionais, seleção de looks e colisão com bordas executam.
- **Não é um teste de jogabilidade nem de FPS.** AABB entre sprites existe; renderização e física completa continuam pendentes.

## Reproduzir

```bash
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testSetAddVar.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testFloatingPointArithmetic.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testIfElse.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testRepeat.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testRepeatUntil.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testWait.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testBroadcastBrickStage.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testMultipleBroadcastReceivers.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testIfOnEdgeBounceOnceRegression.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testWhenStartAsCloneSingle.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testDeleteCloneInParentSpriteDoesNothing.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testCloneBroadcastListenerSameSprite.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testCloneSameLookAsClonerRegression.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testCloneBroadcastListenerOtherSprite.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testCloneTouchesOtherCloneOfSameObject.catrobat
cargo run -p catroid-cli --release --bin project -- "C:/Users/Gilvania/Downloads/pvz picnic demo.catrobat" 1-1
cargo run -p catroid-cli --release --bin project -- "C:/Users/Gilvania/Downloads/pvz picnic demo.catrobat" menu button
cargo run -p catroid-cli --release --bin project -- "C:/Users/Gilvania/Downloads/pvz picnic demo.catrobat" menu "button (9)"
cargo run -p catroid-cli --release --bin project -- "C:/Users/Gilvania/Downloads/pvz picnic demo.catrobat" menu "@20,-446,124" "^25" "@30,-960,255"
cargo run -p catroid-cli --release --bin project -- "C:/Users/Gilvania/Downloads/pvz picnic demo.catrobat" menu "@20,-446,124" "^25" "@30,-306,45"
CATROID_MAX_FRAMES=30 cargo run -p catroid-cli --release --bin project -- "C:/Users/Gilvania/Downloads/Duststorm v1.1.9_build3 (cap2test).newtrobat (1).zip" "Capítulo 1-1" "@10,0,292" "^12" "#20,botoes (1)"
CATROID_MAX_FRAMES=30 cargo run -p catroid-cli --release --bin project -- "C:/Users/Gilvania/Downloads/Duststorm v1.1.9_build3 (cap2test).newtrobat (1).zip" "Capítulo 1-1" "@9,1,30,40" "@10,0,292" ">10,1,35,45" "^11,1" "^12" "#20,botoes (1)"
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testSetGravityForAllActorsAndObjects.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testXYVelocityWithGravity.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testSetMassAndBounceOfObject.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testWhenYouBounceOff.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testWhenYouBounceOffAClone.catrobat
cargo run -p catroid-cli --release --bin physics_bench -- 1,10,100,1000
cargo test -p catroid-project --test real_projects physics_real_glide
cargo test -p catroid-project --test real_projects physics_real_touches_actor_with_rotation -- --exact
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testDirectionLeftRightRotation.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testDirectionNoRotation.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testDirectionWithRotation.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testPointInDirectionDegrees.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testInsertIntoList.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testDeleteItemOfUserList.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testReplaceItemInList.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testDeleteAllElementsFromList.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testBroadcastSpeed.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/All_Bricks.catrobat
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/Pong_Starter.catrobat
```

Os fixtures funcionais, incluindo os quatro clones adicionais, terminam com `sucesso=true`. `testBroadcastSpeed` retorna falha temporal conhecida; `All_Bricks` retorna falha de cobertura intencionalmente; o Pong atinge o limite de seu loop contínuo. O PVZ não tem bricks sem suporte nas nove cenas testadas; o menu passa, e as fases não são contadas como sucesso porque atingem o limite de frames.
