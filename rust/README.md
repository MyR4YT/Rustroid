# Catroid RS

Reescrita incremental em Rust do [Catroid](../README.md), iniciada sobre o commit upstream `9035dc7` (`develop`).

> **Escopo atual:** núcleo de fórmulas, loader `.catrobat`/`code.xml`, runner headless inicial, CLIs e benchmarks. Isto ainda **não** é o aplicativo Android inteiro reescrito. Consulte `PORTING.md` antes de tratar paridade como concluída.

## Executar

No Windows deste host, o Cargo está no toolchain do rustup, não no `PATH` global:

```bash
export PATH="$HOME/.rustup/toolchains/stable-x86_64-pc-windows-msvc/bin:$PATH"
cd C:/Users/Gilvania/Documents/Catroid/catroid-rs
cargo test --workspace
cargo run -p catroid-cli
cargo run -p catroid-cli --release --bin bench -- 200000
cargo run -p catroid-cli --bin project -- crates/catroid-project/tests/fixtures/testSetAddVar.catrobat
```

## Implementado

- Tokens equivalentes aos `InternToken` e AST reutilizável.
- Parser com precedência e associatividade à esquerda do `InternFormulaParser`, inclusive `POW`.
- Operadores aritméticos, lógicos e comparações; coerção de texto/número e `NaN == NaN` do Catroid.
- Funções matemáticas, texto (`LENGTH`, `LETTER`, `SUBTEXT`, `JOIN`, `JOIN3`, `REGEX`) e listas; mutações add/delete/insert/replace/clear e asserção de listas completas.
- Variáveis, listas, sensores e colisões injetáveis por `EvaluationContext`.
- Modo `Decimal128` compatível com `MathContext.DECIMAL128`; modo `FastF64` disponível explicitamente.
- Loader ZIP/`code.xml`, formato legado 0.9x, referências XStream relativas e objetos modernos que apontam para `objectToClone`.
- Runner sequencial e `StepRunner` cooperativo com dados, asserções, movimento e aparência básicos.
- Looks lógicos por nome/índice, dimensões PNG/JPEG com cache e leitura de cabeçalho, e `IfOnEdgeBounceBrick` testado contra a matriz geométrica original.
- `GoToBrick` para último toque histórico, posição aleatória com casts `Float` ou outro sprite; `PointToBrick` com referências XStream, oito direções, mesmo ponto e no-op para alvo ausente.
- `SetRotationStyleBrick` com left-right/all-around/none, sensores `MOTION_DIRECTION` versus `LOOK_DIRECTION`, flip lógico derivado da direção e hitbox sem giro fora de all-around.
- `COLLISION_FORMULA` por AABB equivalente a `Look.getHitbox`, com escala/rotação, visibilidade, originais e clones; sem SAT nem teste de pixels.
- Brilho 0–200, transparência 0–100, matiz 0–200 com wrap, mudanças incrementais, `ClearGraphicEffectBrick` e sensores correspondentes, incluindo `OBJECT_COLOR`.
- Overlays lógicos de `ShowText*` com valor dinâmico da variável, posição, tamanho, cor e alinhamento; eventos lógicos de play/stop de som e espera por duração MP3 lida do ZIP, sem alegar renderização ou saída audível.
- `GoNStepsBackBrick` com z-index 0/3/…, duas camadas virtuais, clamp/overflow, reordenação de vizinhos, clones no topo e hit-test pelo sprite superior.
- `WhenScript` com taps por nome/coordenada, multitouch com IDs e drag, histórico `TouchUtil`, funções `MULTI_FINGER_*` e sensores de contagem; `SceneStartBrick` fresh-start e `SceneTransitionBrick` com backups completos de cena.
- Broadcasts multi-sprite, reinício de receptores, `BroadcastWaitBrick` e `WhenBounceOffScript` para colisões com bordas.
- Assinaturas de eventos indexadas por mensagem/sprite, evitando varredura global de scripts por broadcast.
- `WhenConditionScript` por borda de subida, reavaliado por dependências modificadas; sensores/colisões/RAND permanecem dinâmicos, enquanto toque/inclinação headless são injetáveis e estáticos durante a execução.
- Clones com `objectToClone`, definições `Rc` compartilhadas, jump tables em cache, assinaturas incrementais e agendamento por tarefas ativas.
- `WhenClonedScript`, `DeleteThisCloneBrick`, `WaitTillIdleBrick` e benchmark `clone_bench` para escala de clones.
- `IfLogic*`, `Repeat*`, `Forever*`, esperas, `StopScriptBrick` e timer virtual.
- Achatamento recursivo de `ifBranchBricks`, `elseBranchBricks` e `loopBricks`.
- Rapier2D 0.36.1 com determinism/CCD/sleeping, dynamic/fixed/none com velocidade kinematic, TurnLeft/RightSpeed, materiais, hulls alfa, decomposição V-HACD, joints revolute/fixed, contatos e snapshots de materiais, joints e velocidade/angular/gravidade; 10 UI/m.
- Limites `max_steps`/`max_frames` e sensores físicos injetáveis.
- RNG com semente para testes reproduzíveis.
- Constant folding preservando o modo aritmético escolhido; `RAND` e raízes booleanas não são dobradas, preservando sensores/RNG e o tipo exigido por `AddItemToUserListBrick`.
- `MOD` matemático sem o laço potencialmente gigante do provedor Java.
- Normalização de infinitos e índices de texto em unidades UTF-16, como Java.

## Otimização medida, não prometida

O benchmark compara a **mesma implementação Rust antes/depois do constant folding**, ambos em `FastF64`. Ele não afirma superioridade sobre o aplicativo Android original: isso exige o mesmo dispositivo, projeto Catrobat e cenário de stage.

Na execução mais recente registrada em `BENCHMARK.md`, a fórmula constante passou de 69,178 ms para 2,074 ms por 200 mil avaliações (**33,35×**). O caso dinâmico variou sem ganho conclusivo; os dados e limitações estão no relatório.

## Verificação executada

- `cargo test --workspace`: **110 testes aprovados**.
- `cargo test --workspace --release`: os mesmos **110 testes aprovados**.
- `testSetAddVar.catrobat` real: **9/9 asserções**, 19 bricks executados, sucesso em release.
- `testFloatingPointArithmetic.catrobat` real: **4/4 asserções**, 6 bricks executados, sucesso em release.
- `testIfElse.catrobat`: **6/6 asserções**; `testRepeat` e `testRepeatUntil`: **1/1 cada**; `testWait`: **1/1**.
- `All_Bricks.catrobat`: 47 bricks e três sprites carregados do formato legado.
- `testBroadcastBrickStage.catrobat`: **1/1 asserção**, um broadcast e um receptor iniciado, sucesso em release.
- `testMultipleBroadcastReceivers.catrobat`: **2/2 asserções**, 72 bricks, 106 passos e 33 frames; dois broadcasts e seis receptores iniciados.
- `testIfOnEdgeBounceOnceRegression.catrobat`: **1/1 asserção** e um bounce, incluindo o alias legado `OBJECT_ROTATION`.
- `testWhenStartAsCloneSingle.catrobat`: **1/1 asserção**, um clone e um `WhenClonedScript` iniciado.
- `testDeleteCloneInParentSpriteDoesNothing.catrobat`: **1/1 asserção**; delete no pai é no-op e original+clone respondem ao broadcast.
- Quatro fixtures oficiais adicionais validam listeners, mesmo look, `objectToClone` e colisão AABB entre dois clones com grande borda transparente.
- `clone_bench`: mediana central de três processos com 1.000 clones = **9,314 ms**, 2.021 frames, 7.018 bricks e todos os clones ativos; é simulação, não FPS.
- `physics_bench`: 1.000 corpos dinâmicos + piso fixo, 120 passos em **38,088 ms** (0,317 µs/corpo-passo), sem NaN/tunneling; não é comparação de FPS nem benchmark contra o APK.
- `pvz picnic demo.catrobat`: menu e todas as oito fases sem erros nem bricks sem suporte; `1-1` tem 2 overlays e espera MP3 de 180,408 s, `1-8` tem 1 overlay, OGG não bloqueante e espera de 180,312 s. Medianas: 118,938 + 56,409 ms e 119,260 + 85,521 ms.
- Toque real no menu: `button` produz `menu → 1-1` e `button (9)` produz `menu → 1-8`, cada um com um tap e uma transição via `WhenScript`/`SceneStartBrick`.
- Caminho legítimo por coordenadas: `levels` abre a seleção (`menu=2`), `PointerUp` rearma os sensores e o botão visível entra na fase. `1-1` e `1-8` tiveram dois acertos e uma transição; botão oculto e ponto externo tiveram zero acertos/transições.
- Física real: gravidade passa **4/4**, velocidade **1/1** (`x=-6, y=1`) e `testSetMassAndBounceOfObject` **1/1**, com nove corpos, 56 passos e 12 bounces. Hulls alfa e V-HACD por runs cobrem formas côncavas; massa/borda fecha em 57 frames, contatos em 65 e clones em 62 com dez pares. Joints e snapshots têm testes dedicados. Os três `testPhysicalDirection*` passam 2/2 e `physics/testRotationStyles` fecha 12/12 com fixed rotation por estilo; `MOTION_DIRECTION` segue `90°−atan2(vy,vx)` quando há velocidade, e left/right speed têm sinais/rotação verificados.
- StopSound/z-order: três regressões cobrem parada por sprite+arquivo, oito projetos de limites/frações/NaN e mudança do alvo de toque de `front` para `back`; nenhum `.catrobat` upstream contém esses bricks, então os testes das ações originais são o oráculo.
- Cor: `SetColorBrick`/`ChangeColorByNBrick` seguem os testes das ações Java/Kotlin com 13 asserções de wrap, NaN, texto inválido, defaults e reset. Nenhum `.catrobat` contém ChangeColor; `testColorTouchesColorSetColor` depende de `COLOR_TOUCHES_COLOR` e não é contado como sucesso.
- Rotation styles reais: `testDirectionLeftRightRotation`, `testDirectionNoRotation` e `testDirectionWithRotation` passam **2/2 asserções cada**; uma regressão sintética faz sete verificações de troca dinâmica e outra cobre hitbox. Fixtures PhysicsLook continuam fora do escopo.
- `GoTo`/`PointTo`: 247 `.catrobat` upstream foram inspecionados e nenhum contém esses bricks; cinco regressões sintéticas usam os testes Java/Kotlin originais como oráculo. O fixture real `testPointInDirectionDegrees` passa **2/2 asserções**.
- Mutações reais de listas: `testInsertIntoList` **28/28**, `testDeleteItemOfUserList` **9/9**, `testReplaceItemInList` **1/1** e `testDeleteAllElementsFromList` **2/2** asserções internas, sem erros nem bricks ausentes.
- Declarações `programVariableList/programListOfLists` e `userVariables/userLists` são resolvidas por referência e inicializadas em zero/vazio, inclusive quando usadas apenas em fórmulas.
- Duststorm real: `Capítulo 1-1 → pause → Capítulo 1-1` produziu um fresh-start e uma retomada, mantendo `MapaAtual=0.5`. Após hulls/materiais, o probe de 30 frames do Duststorm executou **359 bricks/417 passos**, sem erros e **sem bricks sem suporte nesse caminho**; o limite continua intencional. Carga 114,232 ms; execução 18,440 ms; dois corpos e nove passos físicos. O resume restaura `gravidade=(0,0)` e `player.vy=0` corretamente; amostras isoladas não provam regressão.
- `testBroadcastSpeed.catrobat`: condições carregadas e executadas, mas **0/1 asserção** no benchmark temporal: Fast=18 e Slow=18; não é registrado como sucesso.
- `Pong_Starter.catrobat`: 4.002 bricks e três bounces em 1.000 frames, sem erros ou bricks sem suporte; AABB já existe, mas renderização e demais subsistemas continuam pendentes.
- CLI principal: saída `Catroid Rust: 7`.

Os resultados por projeto estão em `PROJECTS.md`.

## Licença

AGPL-3.0-or-later, acompanhando a licença do projeto derivado e seus avisos de copyright.
