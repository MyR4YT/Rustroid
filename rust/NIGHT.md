# Trabalho noturno — Catroid Rust (2026-11-24)

## Regra deste registro

- Só marcar uma etapa como concluída com saída real de testes e, quando aplicável, probe de projeto real.
- Não transformar limite intencional de frames em sucesso de jogo completo.
- Não alterar a UI Android nem criar novos cron jobs.
- Os trabalhos locais devem acrescentar aqui implementações, comandos, métricas e bloqueios honestos.

## Agenda confirmada

- `9cb2d579229d` — 03:45, bricks de mutação de listas, entrega local.
- `add9a8912226` — 05:45, `GoTo`/`PointTo`, entrega local.
- `a1df03316310` — 07:15, verificação final sem novos recursos, entrega local.
- `bbbf9471cd0e` — 08:00, resumo no tópico Discord de origem e pergunta sobre a próxima prioridade.

## Falha real do cron e retomada manual

- `bbbf9471cd0e` falhou antes de executar: `Invalid time window: 24:00-08:00`. Não houve execução noturna nem entrega automática; não criar outro agendamento sem autorização.
- O usuário acordou e autorizou continuar manualmente. A etapa de listas foi concluída nesta retomada: add/delete/insert/replace/clear, `AssertUserListsBrick`, bindings `userDataList`, índices/NaN e booleanos preservados.
- Quatro fixtures reais: 28/28, 9/9, 1/1 e 2/2 asserções. Suíte final: **78 testes debug e 78 release**. Clone benchmark adicional: 1.000 clones em 10,729 ms, uma amostra de processo, sem alegar regressão/ganho.

## Continuação — physics/testRotationStyles concluído

- Baseline era 8/10: os corpos giravam por contato mesmo em `NONE`/`LEFT_RIGHT`, alterando a sequência de bounces. `PhysicsObjectStateHandler.updateRotation` exige fixed rotation fora de `ALL_AROUND`.
- `BodyRecord.fixed_rotation` aplica `lock_rotations` no builder e atualiza somente quando o estilo muda. Velocidade angular explícita continua permitida; não se deve testar esse bloqueio chamando `set_angular_velocity`.
- Uma tentativa de offset foi descartada após regressões: `setXInUI/getXInUI` cancelam a metade da largura e o sensor usa o centro do corpo. A solução final mantém as coordenadas anteriores.
- Final na CLI: **12/12 asserções**, dois corpos, cinco bounces no principal e primeiro contato com `vx=-600, vy=0`. Massa e clones voltam a passar junto com o novo fixture.
- Suíte atual: **110 testes debug e 110 release**, check all-targets e build release sem warnings.

## Continuação — PhysicsLook, direção e speed bricks

- `MOTION_DIRECTION` usa `90°−atan2(vy,vx)` quando a velocidade não é zero; parado, mantém direção lógica. `LOOK_DIRECTION` preserva o flip left-right.
- FIXED/NONE passaram de `KinematicPositionBased` para `KinematicVelocityBased`; `(20,20)` permanece e move o corpo. Posições são escritas para todos, direção corporal apenas para dynamic.
- `TurnLeftSpeedBrick`/`TurnRightSpeedBrick` aplicam `+/-graus/s`, fórmula ausente zera e texto inválido/NaN não altera o valor anterior. Dois sprites confirmaram `88,6667` e `91,3333` após oito passos ativos a 10°/s.
- Baseline: `WithRotation` já passava; `NoRotation` e `LeftRightRotation` falhavam `-45` e depois o flip. Final: **2/2 em cada um**, 6/6 na CLI, com `45/45`, `45/90`, `45/-90`.
- Suíte daquele incremento: **109 testes debug e 109 release**, check all-targets e build release sem warnings. Naquele incremento, gravidade, massa e contatos continuavam verdes; `physics/testRotationStyles` ainda não tinha sido incorporado.

## Continuação — materiais e joints restaurados no backup

- `SceneExecutionSnapshot` agora guarda massa/atrito/restituição e definições revolute/fixed por nomes/anchors UI; handles Rapier são recriados. Ordem: corpos → gravidade/materiais → joints → velocidades.
- Teste de cena altera/apaga o estado antes do resume e recupera `(4;0,35;0,65)`, uma fixed joint e `12/-34/45°`. Pêndulo recriado após reset mantém raio ~100, e remover corpo limpa suas definições.
- Suíte daquele incremento: **107 testes debug e 107 release**, sem warnings; `cargo check --workspace --all-targets` e build release passaram.
- CLI release confirmou `pause → Capítulo 1-1`, duas transições/uma retomada, dois corpos, gravidade e velocidades zero; probe de 1.000 frames parou no limite esperado, sem erros/sem suporte no caminho.
- Contatos ativos, sleep e ilhas Rapier ainda não são preservados; PhysicsLook completo e mais tipos de joints continuam abertos.

## Continuação — V-HACD, joints e snapshots concluídos

- Máscaras alfa geram até 256 retângulos e compound V-HACD, com hull como fallback. U gera três retângulos e múltiplas partes após resize.
- Naquele incremento, joints revolute/fixed passaram em pêndulo/solda/remoção como API do motor, não bricks, e ainda não entravam no snapshot. Backups restauram gravidade e velocidades lineares/angulares; transição exige `vy=100` e teste direto valida `12/-34/45°`.
- Suíte daquele incremento: **105 testes debug e 105 release**. Massa fecha em 57 frames, contatos em 65 e clones em 62/dez pares. Physics benchmark: 0,330/0,714/4,147/38,088 ms; clone benchmark: 11,781 ms.
- Duststorm mantém 359 bricks; resume restaura `gravidade=(0,0)` e `player.vy=0`. Carga isolada 114,232 ms; execução 18,440 ms. Naquele momento, materiais/joints/contatos ainda não entravam no snapshot; paridade completa de PhysicsLook continuava aberta.

## Continuação — contatos sprite–sprite e clones concluídos

- `testWhenYouBounceOff`: 7/7 asserções, 67 frames e dois pares; `testWhenYouBounceOffAClone`: 1/1, 62 frames, oito pares e três clones. Started/Stopped são contados até a separação, com índice por alvo e aliases original↔clone.
- Suíte final: **100 testes debug e 100 release**. Physics benchmark: 0,342/0,715/4,236/38,373 ms para 1/10/100/1000 corpos; clone benchmark válido em 12,028 ms.
- Duststorm mantém 359 bricks/417 passos e zero contatos sprite–sprite em 30 frames; carga isolada 164,599 ms e execução 11,489 ms, sem alegar regressão pela carga.
- Limites: um hull convexo por look, sem decomposição côncava, joints ou backup de velocidades. Não há benchmark comparativo contra o APK.

## Continuação — hulls alfa, materiais e paredes concluídos

- `testSetMassAndBounceOfObject` passa 1/1 com nove corpos, 114 passos, 115 frames e 12 bounces. Hulls convexos por alfa substituem cuboides de tela inteira; materiais e eventos de borda têm testes diretos.
- Suíte final: **97 testes debug e 97 release**. Physics benchmark: 0,371/0,709/4,264/38,228 ms para 1/10/100/1000 corpos; clone benchmark válido em 11,595 ms.
- Duststorm: 359 bricks/417 passos/30 frames, dois corpos e nove passos físicos, zero erros/bricks sem suporte. Carga 120,895 ms; execução 11,395 ms.
- Limites: um hull convexo por look, sem decomposição côncava, joints, eventos sprite–sprite ou backup de velocidades. Não há benchmark comparativo contra o APK.

## Continuação — fatia física Rapier2D concluída

- `rapier2d 0.36.1`, enhanced-determinism, full/soft CCD, sleeping, dynamic/fixed/none, gravidade, velocidade e sensores; escala corrigida e validada em 10 UI/m. Workspace passa a exigir Rust 1.86.
- Fixtures reais: gravidade 4/4 e velocidade 1/1, posição final `x=-6, y=1`. Testes diretos provam CCD a 200 m/s, sleeping e repetição determinística.
- Suíte final: **94 testes debug e 94 release**. Physics benchmark: 0,340/0,609/4,071/36,293 ms para 1/10/100/1000 corpos em 120 passos; clone benchmark válido em 11,541 ms para 1000 clones.
- Duststorm: **359 bricks/417 passos/30 frames**, zero erros e nenhum brick sem suporte no caminho. Carga 92,091 ms; execução 11,541 ms.
- Limites: cuboides, sem joints/polígonos/eventos avançados; backups recriam tipos/posições, não velocidades. Não há benchmark comparativo contra o APK.

## Continuação — StopSound/GoNStepsBack concluídos

- StopSound registra parada lógica por sprite/nome/arquivo, sem players. GoNStepsBack tem z-index 0/3/…, duas camadas virtuais, clamp/overflow, vizinhos reordenados, clones no topo e hit-test pelo maior z.
- Três regressões: seleção do arquivo, oito projetos de limites/frações/NaN/default e taps front→back. Nenhum `.catrobat` upstream contém os dois bricks; testes de ação originais são o oráculo.
- Suíte final: **91 testes debug e 91 release**. Duststorm: **356 bricks/417 passos/30 frames**, apenas três bricks de física sem suporte, zero erros, carga 95,085 ms e execução 10,927 ms.
- Clone benchmark: 13,003 ms para 1.000 clones, máximo 23,035; amostra dispersa, sem alegação de regressão/ganho.

## Continuação — SetColor/ChangeColor concluídos

- Matiz lógica 0–200, OBJECT_COLOR, wrap Float, defaults Set=0/Change=25, texto inválido e NaN como no-op e ClearGraphicEffect resetando cor.
- Treze asserções seguem SetColorActionTest/ChangeColorByNActionTest. Nenhum `.catrobat` contém ChangeColor; `testColorTouchesColorSetColor` depende de COLOR_TOUCHES_COLOR e não é contado como sucesso.
- Suíte final: **88 testes debug e 88 release**. Duststorm: **354 bricks/417 passos/30 frames**, cinco entradas sem suporte, zero erros, carga 250,315 ms e execução 10,598 ms; carga isolada não é evidência de regressão.

## Continuação — SetRotationStyleBrick concluído

- Três fixtures reais: left-right, none e all-around passam 2/2 asserções cada. Regressões adicionais cobrem sete mudanças de estilo e hitbox com/sem rotação.
- Suíte final: **87 testes debug e 87 release**. Duststorm: **345 bricks/417 passos/30 frames**, seis entradas sem suporte, zero erros, carga 93,489 ms e execução 10,748 ms.
- Naquele ponto, PhysicsLook e `testPhysicalDirection*`/`physics/testRotationStyles` continuavam fora do escopo; os três primeiros foram incorporados depois, sem sucesso artificial.

## Retomada manual — GoTo/PointTo concluídos

- Varredura real de 247 `.catrobat`: nenhum contém GoToBrick/PointToBrick. Foram usados os testes Java/Kotlin originais como oráculo, sem inventar fixtures.
- Implementados touch histórico, random Float, destino por sprite, referências XStream, oito direções/mesmo ponto, normalização e no-op de alvo ausente. `testPointInDirectionDegrees` real foi integrado com 2/2 asserções.
- Suíte final: **84 testes debug e 84 release**. Duststorm: 341 bricks/417 passos/30 frames, dez entradas sem suporte, zero erros, carga 92,128 ms e execução 10,382 ms.
- Nenhum novo cron foi criado; o agendamento original permanece apenas como registro da falha.

## 01:47–02:39 — declarações de variáveis/listas concluídas

- `UserDataDeclarations` adicionado ao modelo: nomes globais e por `(cena,sprite)`, variáveis em zero e listas vazias, sem valores serializados inventados.
- Parser moderno/legado resolve referências XStream e aceita `<name>`, nome descendente e texto direto. O fallback de texto direto foi necessário para manter os fixtures de clones válidos.
- Regressões novas: referências globais/locais no XML e quatro asserções de variáveis/listas usadas apenas em fórmulas.
- `Tem agua` aparece no sidecar do Duststorm e deixou de gerar erro. O probe manteve `Capítulo 1-1 → pause → Capítulo 1-1`, um fresh-start/um resume, 310 bricks, 417 passos, 28 avaliações AABB e 191 condições em 30 frames.
- Resultado final: **76 testes debug e 76 release aprovados**. Probe release: carga 94,232 ms, execução 9,724 ms; zero erros de fórmula, 15 bricks sem suporte e limite intencional de 30 frames.
- Log: `C:/Users/Gilvania/AppData/Local/hermes/cache/scratch/duststorm-declarations-final.log`.

## Baseline anterior já preservada

- Antes das declarações, 74 testes debug/release passavam com fórmulas, clones, broadcasts, cenas, coordenadas, multitouch/drag e integração PVZ/Duststorm.
- Não reescrever a UI principal do Pocket Code em Rust; manter Kotlin/Java no Android e o Rust como runtime.
