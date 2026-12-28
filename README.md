# Riff

Cliente de escritorio para Spotify en Windows, escrito en Rust con egui.

Riff está basado en [Spotifast](https://github.com/crmne/spotifast), de Carmine Paolino,
publicado con licencia MIT. Es un proyecto independiente, sin relación con Spotify.

## Qué necesitas

- Spotify Premium.
- Una app creada en el [panel de desarrolladores de Spotify](https://developer.spotify.com/dashboard),
  con **Web API** marcada y `http://127.0.0.1:8989/login` como dirección de redirección.

## Instalar

Descarga el archivo `riff-…-setup.exe` de la
[última versión](https://github.com/yexg08/Riff/releases/latest) y ejecútalo. No pide
permisos de administrador. Windows puede avisar que no conoce al autor, porque el instalador
no está firmado con un certificado: **Más información → Ejecutar de todas formas**.

La copia instalada así se actualiza sola.

Abre Riff, pega el Client ID de tu app y aprueba los accesos en el navegador.

## Compilarlo tú

Hace falta Rust (la versión la fija `rust-toolchain.toml`) y las Build Tools de Visual Studio.
Una copia compilada así no se actualiza sola.

```powershell
cargo install --path . --locked --no-default-features --features soloist-native-audio
```

## Desarrollar

La demo usa datos de ejemplo y no toca tu cuenta:

```powershell
cargo run --no-default-features --features soloist-native-audio,demo -- --demo
```

Pruebas, las mismas que corre GitHub:

```powershell
cargo test --locked --no-default-features --features soloist-native-audio,demo
```

Conviene que la carpeta de compilación quede fuera de OneDrive:

```powershell
$env:CARGO_TARGET_DIR = "$env:USERPROFILE\riff-target"
```

## Publicar una versión

Sube el número en `Cargo.toml` (y en `Cargo.lock`) y haz push a `main`. GitHub pasa las pruebas,
arma el instalador, firma la lista de archivos y publica la release. Si la versión ya existe no
publica nada.

La clave de firma se crea una sola vez con `packaging/windows/crear-clave.ps1`.

## Cosas a saber

- Las visualizaciones MilkDrop quedan fuera: necesitan CMake, libclang y vcpkg con GLEW.
- El código para Linux y macOS sigue en `src`, pero aquí no se compila ni se prueba.
- Algunos enlaces de ayuda dentro de la app llevan a las guías de Spotifast.
