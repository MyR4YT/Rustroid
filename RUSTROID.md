# Rustroid

Rustroid é o Pocket Code/Catroid Android com o runtime incremental em Rust incorporado por JNI.

## O que já está integrado

- O app Android, a interface e o renderer libGDX continuam sendo os do Pocket Code normal.
- `libcatroid_android.so` é compilada para `arm64-v8a`, `armeabi-v7a` e `x86_64`.
- Fórmulas compostas apenas por números, textos, operadores e parênteses são avaliadas pelo `catroid-core` Rust no caminho real de `Formula`.
- Variáveis, listas, sensores, colisões e funções fora desse subconjunto continuam usando o interpretador Java como fallback. A ausência da biblioteca também cai no Java; o app não deixa de abrir.
- `RustroidBridge.runCatrobat(path, scene, maxFrames)` carrega e executa um `.catrobat` pelo `StepRunner` Rust e devolve um resumo JSON com frames, bricks, clones, sons, erros e bricks pendentes.
- `RustRuntimeSession` mantém o scheduler Rust persistente e avança um frame por chamada; `load_project` aceita tanto `.catrobat` quanto o diretório descompactado do Pocket Code.
- Quando a criação da sessão é bem-sucedida, `StageListener` não inicializa os scripts Java nem chama `stage.act()` para eles. `RustStageController` aplica os snapshots aos Looks, cria clones somente visuais, sincroniza textos/sons e encaminha multitouch ao Rust.
- A troca de cena no runtime Rust reconstrói os atores da cena correspondente sem reiniciar a sessão. Falhas de criação/step são registradas como `RUST_RUNTIME_FALLBACK` e usam o caminho Java.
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
4. Roda os testes JNI de fórmula e da sessão persistente em um emulador Android x86_64.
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
