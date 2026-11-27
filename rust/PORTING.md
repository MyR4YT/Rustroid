# Estado da portagem

## Vertical slice atual

- [x] Workspace Rust e núcleo independente de Android.
- [x] Parser interno para as funções puras listadas em `function.rs`.
- [x] Avaliador com contexto explícito em vez de singletons Android.
- [x] Otimização determinística e benchmark executável.
- [x] Aritmética `Decimal128` compatível e modo rápido `f64` opcional.
- [x] Suíte de compatibilidade (133 testes, debug e release).
- [ ] Execução diferencial automatizada contra a JVM e ampliação da suíte original.
- [x] Leitura de `code.xml` e `.catrobat` com cenas.
- [x] Conversão inicial do formato legado 0.9x, referências XStream e objetos modernos por referência, incluindo templates `objectToClone`.
- [ ] Escrita/round-trip de `code.xml` e `.catrobat`.
- [x] Runner sequencial de `StartScript` com dados, asserções, movimento e aparência básicos.
- [x] `StepRunner` cooperativo com `IfLogic*`, `Repeat*`, `Forever*`, esperas e timer virtual.
- [x] Achatamento de listas aninhadas modernas e limite para loops infinitos.
- [x] Looks lógicos com dimensões PNG/JPEG em cache, seleção por nome/índice e sensores associados.
- [x] Brilho/transparência/matiz absolutos e incrementais, reset de efeitos e limites equivalentes ao `Look`; cor usa wrap 0–200, `OBJECT_COLOR`, defaults 0/25 e no-op para NaN/texto inválido.
- [x] `ShowTextBrick`/`ShowTextColorSizeAlignmentBrick` como overlays lógicos dinâmicos e `PlaySound*`/`StopSoundBrick` como eventos lógicos; espera de som por metadados MP3.
- [x] `WhenScript` por taps agendados, hit-test AABB por maior z-index, pass-through de decoração sem listener e revisão de input.
- [x] `GoNStepsBackBrick` com camadas virtuais, truncamento, clamp/overflow, vizinhos reordenados sem mudar índices de tarefas, clones no topo e compactação de z ao excluir clones.
- [x] Multitouch por ID, drag, histórico 1-based, `MULTI_FINGER_X/Y`, `MULTI_FINGER_TOUCHED`, `INDEX_CURRENT_TOUCH`, `FINGER_TOUCHED`, `NUMBER_CURRENT_TOUCHES` e `LAST_FINGER_INDEX`.
- [x] `UserDataDeclarations`: nomes globais e por `(cena,sprite)`, referências XStream, texto direto/`<name>`/descendente, variáveis em zero e listas vazias mesmo quando usadas apenas em fórmulas.
- [x] Add/delete/insert/replace/clear de listas, com truncamento/NaN e limites do Catroid; `AssertUserListsBrick` resolve `userDataList`, compara tamanho/itens e os quatro fixtures reais passam. Raízes booleanas não são constant-folded para `AddItem` preservar `"true"/"false"`.
- [x] `GoToBrick` touch/random/other-sprite e `PointToBrick`, incluindo `destinationSprite`/`pointedObject`, `spinnerSelection` 80/81/82, casts `Float`, direção normalizada e alvos ausentes. Não há fixtures `.catrobat` desses dois bricks no upstream; os testes sintéticos seguem os testes de ação originais.
- [x] `SetRotationStyleBrick` (`selection` 0/1/2), `LOOK_DIRECTION` ±90/90 ou direção real, `MOTION_DIRECTION` preservado e `stage_rotation` zero fora de all-around; três fixtures reais passam e PhysicsLook permanece separado.
- [x] `SceneStartBrick` com fresh-start e dados locais preservados separadamente por cena.
- [x] `SceneTransitionBrick`/`sceneForTransition` com snapshot de `RuntimeScene`, tarefas/pc/waits/loops, gatilhos, clones, overlays, broadcasts e dados locais; resume reavalia gatilhos e atualiza textos com globais atuais.
- [x] `IfOnEdgeBounceBrick` com a matriz geométrica original de todos os ângulos e cantos.
- [x] `COLLISION_FORMULA` com AABB de `Look.getHitbox` como broad phase e polígonos alfa transformados como narrow phase, cobrindo escala, rotação, visibilidade, concavidade e clones; `TapAtBrick` e `WhenTouchDownScript` usam o fluxo real de pointer down/up.
- [x] `BroadcastBrick`/`BroadcastScript` multi-sprite com reinício de receptores e múltiplas instâncias por mensagem.
- [x] `WhenBounceOffScript` genérico para eventos de borda; seletores de outros sprites não disparam nesse caso.
- [x] `BroadcastWaitBrick` com espera por todos os receptores e liberação de esperas antigas ao reiniciar tarefas.
- [x] Assinaturas de broadcast/bounce indexadas por mensagem/sprite, sem varrer todos os scripts por evento.
- [x] `WhenConditionScript` por borda de subida, com dirty tracking por variável/lista; sensores dinâmicos permanecem voláteis e entrada headless estática é avaliada sob demanda.
- [x] Clones com self-clone e `objectToClone`, `WhenClonedScript`, `DeleteThisCloneBrick` e `WaitTillIdleBrick`.
- [x] Definições `Rc` compartilhadas, jump tables reutilizadas, assinaturas incrementais e conjunto dinâmico de tarefas ativas.
- [ ] Clones avançados (colisões/cenas/recursos), demais eventos e paridade temporal completa com libGDX.
- [x] Fatia física Rapier2D 0.36.1: enhanced-determinism, CCD, sleeping, dynamic/fixed/none com velocidade kinematic e fixed rotation por estilo, gravidade/velocidade/TurnLeftRightSpeed/materiais, hulls/V-HACD por alfa, paredes/eventos, joints revolute/fixed, glide com backup de tipo/velocidades/gravidade e snapshots de materiais, joints e velocidade/angular/gravidade; dezessete fixtures reais passam, incluindo os onze da pasta oficial `catrobatTests/physics`; seleção Look/PhysicsLook por recursos, hangup/non-colliding/activeArea, bounce físico com threshold e `movedBySteps`, e cópia completa de materiais/velocidades em clones têm regressões dedicadas.
- [x] Player desktop inicial com Macroquad/Rodio: scheduler observável, input mouse/multitouch, texturas/z/rotação/flip/transparência/texto e MP3/OGG/WAV reais; ver `PLAYER.md`.
- [ ] Física avançada completa (todas as ações PhysicsLook, joints adicionais e paridade temporal); renderização completa de pen/câmera/shaders, SoundManager e sensores físicos.
- [ ] Editor visual de bricks e demais telas Android.
- [ ] Bluetooth, LEGO/Arduino/Raspberry, NFC, rede e serviços web.
- [ ] APK/AAB Android e testes instrumentados em dispositivos.
- [ ] Paridade funcional e benchmark comparativo com o APK original.

## Limites conhecidos desta etapa

1. **Não há shell Android/editor.** Existe player desktop inicial (`catroid-player`), mas ele não é um substituto instalável do Pocket Code; a CLI headless continua disponível.
2. Funções dependentes de hardware/câmera/cor (`ARDUINO*`, `COLOR_*`, detecção de objetos etc.) ainda não foram portadas. `MULTI_FINGER_X/Y`, `MULTI_FINGER_TOUCHED` e `INDEX_CURRENT_TOUCH` já funcionam com o histórico headless de toques.
3. `FastF64` pode divergir no último bit. O runner usa `Decimal128` por padrão, e o folding usa o mesmo modo escolhido para a avaliação.
4. A correção automática de parênteses de `InternFormulaUtils.applyBracketCorrection` ainda não foi portada; tokens malformados retornam erro estruturado.
5. Texto indexa por UTF-16 como Java. Um índice que isole metade de um surrogate pair produz replacement character, pois `String` Rust precisa ser UTF-8 válido.
6. `MOD` como **operador binário** retorna zero para reproduzir o `switch` atual de `FormulaElement.java`; `MOD(...)` como função implementa o comportamento matemático otimizado.
7. O benchmark mede apenas o núcleo Rust, não o jogo/stage Android nem o Java original.
8. O `StepRunner` executa tarefas em round-robin; não reproduz todos os delays e interleavings do libGDX.
9. `Pong_Starter` executa 4.002 bricks e três bounces em 1.000 frames, sem erros ou bricks sem suporte, e para no limite; ainda não é jogável porque faltam renderização e demais subsistemas. AABB entre sprites existe, mas não substitui física, SAT ou colisão por pixels.
10. O formato legado suporta os padrões observados em `Pong_Starter` e `All_Bricks`; outras versões intermediárias precisam de fixtures adicionais.
11. Demais gatilhos ainda não foram portados. O `HeadlessRunner` sequencial não despacha eventos; use o `StepRunner`.
12. `COLLIDES_WITH_FINGER` vale zero por padrão no headless e pode ser injetado; sensores de entrada são constantes durante uma execução, ainda sem uma linha do tempo de gestos.
13. `testBroadcastSpeed` executa, mas falha sua asserção: Fast=18 e Slow=18, sem o fator 2 esperado. O scheduler ainda não reproduz a vantagem temporal dos broadcasts do libGDX.
14. O dirty tracking reduz avaliações de fórmulas, mas ainda percorre a lista de gatilhos por frame; agrupamento adicional será necessário para escala extrema de clones.
15. Clones excluídos viram tombstones e têm estado/localidade removidos, mas tarefas/assinaturas permanecem alocadas até o fim da cena; compactação posterior ainda é necessária.
16. O benchmark de clones mede simulação do scheduler, não renderização/FPS nem memória.
17. `pvz picnic demo.catrobat` carrega 9 cenas/186 sprites/1.053 scripts/6.152 bricks. Menu e todas as fases executam sem erros/bricks sem suporte; o menu termina com sucesso, enquanto as fases atingem 1.000 frames por seus loops e pela espera da música.
18. Texto é estado de overlay, não bitmap renderizado; play/stop de som são eventos lógicos, não saída audível nem players ativos. OGG não exige duração para `PlaySoundBrick`, mas esperas sem metadados falham explicitamente. Limite de sete players, stop-all/restart e paridade completa do `SoundManager` continuam pendentes.
19. `with_tap` injeta diretamente no sprite e pode ignorar visibilidade; `with_tap_at_position` exige AABB visível e atravessa sprites sem `WhenScript`. Multitouch/drag existem no runner headless, mas ainda não há integração com eventos Android nem cobertura alfa por pixel. Trocas de cena existem no `StepRunner`, não no runner sequencial.
20. O backup de cena copia o estado lógico e tem custo proporcional à cena/tarefas/joints, ainda sem benchmark de escala. Tipos/posições/formas, gravidade, materiais, joints e velocidades lineares/angulares são restaurados; contatos ativos, sleep e ilhas Rapier não são preservados; texturas, câmera e `SoundBackup` audível continuam fora. Após Rapier, o Duststorm executa 359 bricks sem entradas sem suporte no probe de 30 frames.
21. `GoTo`/`PointTo`/rotation styles/cor não implementam shaders nem renderização; a física usa hull ou compound V-HACD (fallback acima de 256 retângulos), sem cobertura completa de PhysicsLook. `COLOR_TOUCHES_COLOR` e demais ações físicas continuam pendentes; joints revolute/fixed são API do motor, não bricks Catroid, mas suas definições entram no snapshot. Contatos sprite–sprite disparam no último Stopped e cobrem clones. A posição aleatória reproduz a fórmula `Float` e é reproduzível por semente Rust, não a sequência de `Math.random()` da JVM. Os três fixtures `testPhysicalDirection*` passam 2/2 com direção por velocidade e flip; `physics/testRotationStyles` também passa 12/12 com bloqueio de torque fora de ALL_AROUND.

## Próxima fronteira recomendada

Ampliar PhysicsLook, preservar contatos/sleep em backups, medir/compactar snapshots e tombstones e atacar paridade temporal, renderização de texto e backend real de áudio. O Pong mantém a baseline de 4.002 bricks, 4.004 passos, três bounces e 1.000 frames; o clone benchmark mantém 1.000 clones como teste de escala do scheduler.
