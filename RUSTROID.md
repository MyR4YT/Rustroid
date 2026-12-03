# Rustroid

Rustroid é o Pocket Code/Catroid Android com o runtime incremental em Rust incorporado por JNI.

## O que já está integrado

- O app Android, a interface e o renderer libGDX continuam sendo os do Pocket Code normal.
- `libcatroid_android.so` é compilada para `arm64-v8a`, `armeabi-v7a` e `x86_64`.
- Fórmulas compostas apenas por números, textos, operadores e parênteses são avaliadas pelo `catroid-core` Rust no caminho real de `Formula`.
- Variáveis, listas, sensores, colisões e funções fora desse subconjunto continuam usando o interpretador Java como fallback. A ausência da biblioteca também cai no Java; o app não deixa de abrir.
- `RustroidBridge.runCatrobat(path, scene, maxFrames)` carrega e executa um `.catrobat` pelo `StepRunner` Rust e devolve um resumo JSON com frames, bricks, clones, sons, erros e bricks pendentes.
- `RustRuntimeSession` mantém o scheduler Rust persistente e avança um frame por chamada; `load_project` aceita tanto `.catrobat` quanto o diretório descompactado do Pocket Code.
- Quando a criação da sessão é bem-sucedida, `StageListener` não inicializa os scripts Java nem chama `stage.act()` para eles. `RustStageController` aplica os snapshots aos Looks, cria clones somente visuais, sincroniza textos/sons e encaminha multitouch ao Rust por um capture listener, antes que um `Look` consuma o evento.
- A troca de cena no runtime Rust reconstrói os atores da cena correspondente sem reiniciar a sessão. O snapshot só é aplicado depois da troca das definições: o áudio anterior é limpo, os novos sons usam os sprites certos e o input é reinstalado. Falhas de criação/step são registradas como `RUST_RUNTIME_FALLBACK` e usam o caminho Java.
- `RustFramePacer` usa acumulador de tempo real para manter a taxa configurada (60 TPS por padrão) independentemente do FPS renderizado, com limite anti-espiral de oito passos por frame no padrão. `RustStageController` interpola somente posição/direção entre snapshots; lógica, colisões e toques continuam no tick lógico. Harness local confirmou 60 TPS com render a 30, 60 e 144 FPS.
- **Project options → Logic ticks per second (TPS)** salva `<ticksPerSecond>` no cabeçalho do projeto (padrão 60; negativos inválidos). Valores positivos usam acumulador e limite anti-espiral escalonado; `0` executa um passo por render, usa o snapshot atual e chama `EGL14.eglSwapInterval(display, 0)` para solicitar VSync desligado. O driver Android pode recusar/ignorar o pedido; o log `RUST_TPS` informa `swapIntervalApplied`. Harness cobre 60/120 TPS e modo zero; instrumentação cobre round-trip XML de 0 e 120.
- `RustPoseInterpolator` preserva a pose de origem durante todos os TPS de um mesmo render; snapshots subsequentes atualizam só o destino. O harness `0→10→20` confirma interpolação desde 0 e continuação nos frames sem passo.
- No corpo dos loops, todos os bricks instantâneos da iteração (`PointTo`, `Move`, variáveis, visuais etc.) executam no mesmo frame e a cedência ocorre no fim da iteração, espera real ou broadcast. Fora dos loops, a semântica de uma ação comum por frame de `SequenceAction` é preservada. Regressão em seis frames: 60 só Move, 60 com PointTo e 60 com WaitUntil verdadeiro. `testMultipleBroadcastReceivers` mantém 2/2 asserções e 68 bricks/100 passos/28 frames; `testGravityAndGliding` preserva 659; o Pong passa com 16.080 bricks/16.082 passos/1.000 frames sob a nova cadência dos loops.
- Identidade Android: `applicationId=com.myr4.rustroid`, label interno/manifest `Rustroid` e launcher gerado de `Rustroid-icon.jpeg` (2048×2048), com PNGs legados de 48–192 px e drawable adaptativo. O namespace Java permanece `org.catrobat.catroid` para compatibilidade do código e dos testes.
- Estabilidade do Project Double: profile de 2.000 frames do `Survival` mediu scheduler com mediana 0,988 ms, p99 2,537 ms e máximo 8,829 ms; `snapshot_json()` teve mediana 0,316 ms e máximo 1,692 ms (~14 KB/frame), sem frames acima de 16,7 ms nesses caminhos. No renderer, cada clone decodificava a imagem, criava outra textura GL e compilava shader. `RustSharedLookData` agora compartilha pixmap/textura do original com `TextureRegion` independente para flip; `dispose()` não libera o asset compartilhado e shaders ficam preguiçosos até haver efeito. Teste com mocks cobre identidade dos recursos, flip e não-descarte. A melhora de FPS no aparelho precisa ser confirmada pelo usuário.
- `StoreCSVIntoUserListBrick` usa `STORE_CSV_INTO_USERLIST_COLUMN` e `STORE_CSV_INTO_USERLIST_CSV`, limpa a lista antes das fórmulas e substitui seus valores por texto. O parser O(n) detecta `,`/`;`, trata aspas, escapes, CRLF e linhas incompletas sem materializar a tabela nem os demais campos. Os cinco projetos oficiais passam com 9 asserções; o teste de escala extrai a sétima coluna de 20.000 linhas/oito colunas (1.111.120 bytes) em 6,639 ms no release local.
- **Colocar Visualmente** usa um conversor único entre coordenadas virtuais centradas/Y-up e view Android/Y-down. O editor permite overflow além do viewport virtual sem alterar o Stage, e o pinch zoom de 0,25× a 8× escala cenário e sprite juntos, sem aplicar zoom duas vezes à posição. Um dedo arrasta o objeto, dois dedos fazem pan/zoom pelo centro e distância dos ponteiros, e double-tap posiciona o objeto. A preferência **Colocar Visualmente Legado**, desligada por padrão, abre uma cópia do fluxo anterior com layout próprio. Testes `MotionEvent` cobrem round-trip, drag, pan, double-tap, pinch, ausência de zoom² e roteamento do legado; a confirmação visual final no aparelho fica com o usuário.
- O renderer usa `SpriteBatch` compartilhado pelo `Stage` (capacidade 1.000). Compartilhar texturas entre clones permite mais lotes, mas não existe garantia de um único draw call: trocas de textura e os shaders por `Look` podem forçar flush. Não há atlas global nem batching customizado separado do libGDX.
- `UserDefinedBrick`/`UserDefinedScript` modernos resolvem ID no mesmo sprite ou clone, preservam argumentos por nome/posição e avaliam `USER_DEFINED_BRICK_INPUT` num escopo separado. Cada chamada cria uma tarefa filha com espera do pai, permitindo aninhamento e recursão; reinícios cancelam a cadeia antiga. `screenRefresh=false` remove o atraso dos loops dentro dos limites do scheduler. Fixtures reais cobrem `counter=6`, recursão e fast mode; o runner sequencial antigo continua sem essa chamada e a paridade temporal exata com o upstream não é declarada.
- **Criar bloco**, no menu de três pontos do projeto, reutiliza o editor de Meus Blocos com `ProjectDefinedBrick` rosa-choque `#FF1493`. Definição e `ProjectDefinedScript` ficam no `Project`; o corpo é anexado apenas ao sprite proprietário para edição e removido temporariamente durante a serialização, evitando duplicatas. A categoria de qualquer sprite lista a chamada global, e o parser Rust injeta o corpo por UUID em todos os chamadores. O round-trip Java→XML→Java confere uma única definição e a fixture real com dois sprites passa com `counter=12`, uma asserção e nenhum brick pendente.
- `visual_frame_snapshot()` evita copiar variáveis/listas e o mundo físico para cada frame da ponte. A avaliação copia apenas as variáveis referenciadas e compartilha listas com `Rc`; mutações usam copy-on-write, preservando clones e backups de cena.
- Ao terminar ou fechar o Stage, `exportUserData()` lê o estado real do `Execution`, inclusive backups das cenas já visitadas. `RustUserDataSync` devolve variáveis e listas globais/locais ao modelo Java lido pelo editor; clones não sobrescrevem as declarações originais e nenhum dado extra é copiado nos frames visuais comuns.
- O player desktop em Macroquad continua em `rust/crates/catroid-player`; ele não é empacotado no APK.

O scheduler é Rust quando o log mostra `RUST_RUNTIME_ACTIVE`; o renderer continua sendo o libGDX do Pocket Code. Bricks ainda não portados aparecem em `RUST_RUNTIME_UNSUPPORTED`, portanto a integração continua incremental e não cobre todos os subsistemas Android.

## Estrutura

- `catroid/`: app Android oficial baseado em `Catrobat/Catroid`, branch `develop`.
- `rust/crates/catroid-core`: parser, fórmulas, valores e operadores.
- `rust/crates/catroid-project`: loader `.catrobat`, scheduler, clones, eventos, física e runner headless.
- `rust/crates/catroid-android`: fronteira JNI segura e serialização JSON.
- `RustroidBridge.java`: carregamento seguro da biblioteca e API Java.
- `RustRuntimeSession.java` e `runtime.rs`: sessão live por handle, canais de frames/input e snapshots JSON.
- `RustStageController.java`: ponte entre o scheduler Rust e os atores libGDX.
- `RustroidFormulaInterpreter.java`: subconjunto constante com fallback Java.

## GitHub Actions

O workflow `.github/workflows/rustroid.yml`:

1. Executa os testes portáteis de `catroid-core`, `catroid-project` e `catroid-android`.
2. Compila as três bibliotecas Android com `cargo-ndk`, API mínima 28.
3. Executa `assembleCatroidDebug` e `assembleCatroidDebugAndroidTest` com JDK 21.
4. Roda os testes JNI de fórmula, sessão persistente e 28 asserções de listas em um emulador Android x86_64, imagem AOSP ATD API 34 sobre `macos-15-intel`. `-PfailOnAndroidTestFailure=true` impede que o `ignoreFailures` histórico do Catroid esconda regressões.
5. Confere as três `libcatroid_android.so` dentro do APK.
6. Publica os artefatos `rustroid-debug-apk` e `rustroid-native-libs`.

Não são necessários segredos de assinatura para o APK debug; ele usa o keystore de desenvolvimento já existente no Catroid.

## Validação local opcional

O Android/Gradle pode ficar inteiramente no Actions. Para testar somente o Rust:

```bash
cd rust
cargo test -p catroid-android -p catroid-core -p catroid-project
```

Os projetos externos grandes (PVZ, Spinyard e Duststorm) são opcionais nos testes. Os fixtures `.catrobat` necessários aos testes portáteis estão versionados.
