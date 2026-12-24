# Enchufa: backlog y plan de sprints

Actualiza los drivers de Windows desde fuentes oficiales y diagnostica puertos USB, concentradores y periféricos.

Estado: Sprint 0 aprobado (prototipo y logo A). Sprint 1 en curso.

**Principio del producto:** automático por defecto. La app detecta, decide y arregla sola lo que es reversible. Solo interrumpe si hace falta permiso o hay que mover algo con la mano.

## Dirección de diseño

Según el modo `new-ui` de mi laboratorio de diseño.

1. **Producto:** revisa los drivers y los cables de tu PC, arregla lo que es seguro y te dice qué mover con la mano.
2. **Carácter:** táctil, franco, bromista.
3. **Mundo:** la trasera de un PC, con su chapa, sus puertos azules y sus cables de goma.
4. **Momentos:** el panel de puertos con cables vivos. El resto de la pantalla es silencioso.
5. **Firma:** el cable. La velocidad del pulso representa la del USB, y cada aparato pone la cara de cómo está.

## Decisiones técnicas

| Decisión | Motivo | Alternativa |
|---|---|---|
| Rust + Tauri 2 | El prototipo web pasa casi tal cual a la app, memoria segura en la parte con privilegios y camino a macOS | .NET 10 + WinUI 3: integración más directa con Windows, pero la interfaz habría que rehacerla para macOS |
| Fuente principal: Windows Update Agent API | Interfaz documentada por Microsoft, que ya empareja cada driver con su hardware | Base de datos propia: inviable de mantener y con riesgo legal y de seguridad |
| Fabricantes: enlace a su web oficial | No redistribuimos binarios ni extraemos datos de sus webs | Descarga directa, solo donde el fabricante la permita por escrito |
| Copia y restauración: `pnputil` | Herramienta incluida en Windows | Copiar carpetas a mano |
| Inventario y errores: SetupAPI y CfgMgr32 | Códigos de problema reales de cada dispositivo | Interpretar la salida de texto de comandos |

## Límites de la primera versión

- No habrá un catálogo de millones de drivers como el que anuncia AVG. Habrá lo que ofrece Windows Update y enlaces oficiales.
- BIOS y firmware nunca se instalan solos.
- Un cable malo, un puerto roto o la falta de corriente se diagnostican, pero no se arreglan por software.
- La corriente que Windows conoce es la que declara cada aparato, no una medida real.

## Sprints

Cada sprint empieza con un prototipo que apruebas y termina con una versión que puedes probar.

### Sprint 0: prototipo y viabilidad
- [x] Fuentes de drivers viables
- [x] Prototipo navegable, claro y oscuro, ancho y estrecho
- [x] Tres propuestas de logo
- [x] Aprobación del prototipo y del logo A (22-dic-2026)
- [x] Nombre «Enchufa», Rust y repositorio público con licencia privativa (22-dic-2026)
- [x] Repositorio con integración continua

### Sprint 1: ver sin tocar (v0.1)
- [x] Inventario de dispositivos y código de error de cada uno
- [x] Lectura de eventos de Windows y del diario de instalación de drivers
- [x] Reglas que cruzan ambos y dicen quién lo arregla: app, app con permiso o persona
- [x] Detección de «empezó tras cambiar el driver»
- [x] Informe en JSON y HTML, sin números de serie
- [x] Prototipo del Diario
- [x] Diario y botón de actualizar aprobados (22-dic-2026)
- [x] Prueba automática en un Windows real en cada subida
- [ ] Prueba en dos equipos con Windows y ajuste de umbrales con datos reales
- [x] Fecha y proveedor de cada driver
- [x] Primer equipo real: cada disco con su nombre, cuelgues de NVIDIA, Bluetooth duplicado y fuera los avisos de Microsoft Store (0.2.1)
- [ ] Salud de cada disco (SMART), que pide permisos de administrador
- [ ] Firma de cada driver
- [x] Mapa de aparatos y concentradores
- [x] Primera ventana con Tauri: Conexiones, Drivers, Diario y Ajustes
- [ ] Botón «Actualizar Enchufa» (hecho, a falta de la primera versión publicada): busca la última versión en las Releases del repositorio, la descarga, comprueba la firma y reinicia
- [ ] Actualización automática al cerrar, que se puede apagar

Aceptación: no pide permisos de administrador y no cambia nada. Coincide con el Administrador de dispositivos en dos equipos.

### Sprint 2: diagnóstico USB (v0.2)
- [ ] Aviso cuando un aparato va por debajo de su velocidad
- [ ] Corriente declarada frente a la disponible
- [ ] Historial de desconexiones y detección en vivo al mover un cable
- [ ] Reinicio de un dispositivo concreto

### Sprint 3: actualizar con red de seguridad (v0.3)
- [x] Búsqueda en Windows Update, opcionales incluidos (0.2.2, solo busca)
- [x] Motor del cambio: copia, instalación, prueba, vuelta atrás y recuperación tras un apagón. Probado en la CI con drivers reales y fallos provocados. Aún no se usa desde la ventana
- [x] Conectado a la ventana, con el permiso de Windows y las pantallas del prototipo aprobado (0.6.0)
- [x] Descargar e instalar desde Windows Update una actualización concreta (0.6.0). En la CI se prueba con una de Defender: allí no hay drivers pendientes
- [ ] Verlo con un driver real en un equipo real, cuando Windows Update ofrezca uno
- [x] Punto de restauración, comprobando que existe (0.6.0)
- [ ] Probar el punto de restauración en Windows 11: las máquinas de GitHub son Windows Server y no lo tienen
- [x] Al abrir Enchufa, terminar o deshacer lo que un apagón dejó a medias (0.6.0)
- [ ] Cancelar la descarga de un driver a medias
- [x] Borrar las copias que ya no hacen falta (0.6.0)
- [ ] Instalar varios drivers seguidos con un solo permiso
- [ ] Pantalla de copias

Aceptación: probado antes en máquina virtual con instantánea. Un fallo provocado recupera el driver anterior.

### Sprint 4: seguridad de drivers (v0.4)
- [ ] Contraste con la lista de drivers vulnerables de Microsoft
- [x] Aviso de GIGABYTE Control Center vulnerable, por la versión instalada (0.3.0)
- [ ] Aviso de sus drivers sueltos si el programa ya no está
- [ ] Contraste con LOLDrivers, tras revisar su licencia
- [ ] Retirada guiada con copia

### Drivers de fabricantes (repartido entre los sprints 3, 4 y 5)
- [x] Alcance aprobado (22 dic 2026)
- [x] Prototipo del permiso y la vuelta atrás, aprobado (22 dic 2026)
- [x] Estudio de viabilidad: [docs/drivers-de-terceros.md](docs/drivers-de-terceros.md)
- [x] Comprobar y lanzar un programa de fabricante descargado por el usuario: GIGABYTE Control Center (0.3.0)
- [ ] Comprobar e instalar un driver suelto descargado por el usuario, con copia y vuelta atrás
- [ ] Primer conector con descarga

### Sprint 5: piloto automático (v0.5)
- [ ] Vigilancia en segundo plano: reacciona a los eventos cuando ocurren, sin esperar al análisis semanal
- [ ] Escalera de reparación: reiniciar el dispositivo, reinstalar, volver atrás, avisar. Se detiene en cuanto funciona
- [ ] Freno: máximo de intentos por dispositivo y día, para no entrar en bucle
- [ ] Comprobar el resultado en los días siguientes y deshacer lo que no mejore
- [ ] Diario con «Deshacer» en cada acción
- [ ] Momento oportuno: ni con batería, ni jugando, ni en una videollamada

### Inglés (v0.4.0)
- [x] Todos los textos en un catálogo por idioma: ventana, motor, informe y consola
- [x] Idioma según Windows, con opción en Ajustes. Inglés si no hay traducción
- [x] La CI falla si falta una traducción

### Trazabilidad ([docs/trazabilidad.md](docs/trazabilidad.md))
- [x] Aviso de reinicio, registro de cada paso y comprobación de la versión, también tras reiniciar (0.5.0)
- [x] Prueba en el PC de Alberto: descubre que el número del paquete no es el del programa. Comparación por módulos (0.5.1)
- [ ] Ver «Hecho y comprobado» en una actualización real, con la próxima versión de GIGABYTE Control Center
- [ ] Comprobar tras reiniciar aunque no se abra Enchufa

### Prioridad de seguridad ([docs/seguridad-cve.md](docs/seguridad-cve.md))
- [x] Cuadro de seguridad: comparación dentro del PC, con «Sin datos» cuando no se puede saber (0.5.0)
- [ ] Revisar las condiciones de uso de los boletines de NVIDIA y de los registros CVE antes de vender
- [ ] Añadir fabricantes: AMD, Realtek, MediaTek, Intel
- [ ] Tarea diaria que reúne CISA, NVIDIA y avisos de fabricantes en una lista firmada
- [x] Módulo de almacenamiento de GIGABYTE Control Center y su CVE (0.5.1)

### Sprint 6: publicación (v1.0)
- [ ] Consultar a Microsoft si admite una app que instala drivers de terceros ([docs/tienda.md](docs/tienda.md))
- [ ] Edición MSIX probada
- [ ] Matriz de QA completa
- [ ] Política de privacidad y ficha de la Store en español e inglés
- [ ] Tráiler en los dos idiomas, grabado con la app real
- [x] Reparto entre lo gratuito y lo de pago, con 14 días de prueba ([docs/venta.md](docs/venta.md))
- [x] Licencia con permiso para auditar y página del ciclo seguro
- [ ] Decidir el precio
- [x] Prototipo de la tabla de Ajustes y del aviso único, aprobado
- [ ] Construir la tabla de Ajustes, la prueba de 14 días y el aviso único
- [ ] Decidir qué pasa con la descarga gratuita de GitHub
- [ ] Notas de cada versión en los dos idiomas: hoy se verían en el idioma en que se escriban
- [ ] Preguntar por escrito a Stripe si admite Enchufa ([docs/venta.md](docs/venta.md))
- [ ] Certificado de firma para la edición web
- [ ] Enviar cada versión a Microsoft Defender para su análisis
- [x] Generar la clave de firma de las actualizaciones y guardar sus dos secretos en GitHub (Alberto)
- [x] Ensayo de firma en GitHub: la firma de la 0.5.2 corresponde a la clave pública que lleva la app
- [x] Primera versión publicada, la 0.5.2
- [ ] Prueba de una actualización de verdad, de una versión a la siguiente
- [x] Probar la 0.4.0 en el PC de Alberto: instalada, y acepta el instalador firmado de GIGABYTE Control Center
- [x] GIGABYTE Control Center seguía en la 26.11.17.01 porque es la que trae el paquete 26.12.14.01
- [ ] Instalador firmado, actualización de la app y README en español e inglés
- [ ] QA en al menos dos equipos y comprobación con AVG

### Más adelante
- [ ] **macOS:** diagnóstico USB y avisos de actualización del sistema. Los drivers de Apple llegan con macOS, así que la parte de drivers no se traslada tal cual.
- [ ] Windows sobre ARM
- [ ] Paquete de drivers para equipos sin red

## Qué eventos lee

| Registro | Eventos | Para qué |
|---|---|---|
| System | 219 | Un driver no carga. Se ignora WudfRd, que avisa al arrancar y después carga |
| System | 7, 11, 51, 129, 153, 157 | Discos con sectores malos, lentos o que se desconectan |
| System | 4101 | La gráfica deja de responder |
| System | 41, 1001 | Apagones y pantallazos azules, por separado |
| System | 20 | Actualizaciones que fallan una y otra vez |
| Kernel-PnP/Configuration | 400, 411 | Cambios de driver y dispositivos que no arrancan |
| CodeIntegrity/Operational | 3023, 3033, 3077 | Drivers bloqueados por seguridad |
| setupapi.dev.log | Secciones fallidas | Instalaciones de drivers sin terminar |

Que un fallo empiece después de cambiar un driver es un indicio, no una prueba. Por eso volver atrás pide permiso y luego se comprueba si funcionó.

## Seguridad (SDLC)

| Amenaza | Control |
|---|---|
| Driver manipulado o sin firma | Verificar la firma antes de instalar. Sin firma válida no se instala y no hay botón para saltárselo |
| Abuso del componente con privilegios | Proceso aparte y mínimo, con lista cerrada de operaciones y validación de quien llama |
| Inyección de comandos | Llamadas directas a la API. Con `pnputil`, argumentos separados y nunca una consola |
| Volver a una versión vulnerable | Comprobar la lista de vulnerables también al restaurar |
| Reparar en bucle | Límite de intentos y parada al primer éxito |
| Evento falsificado para provocar una acción | Un evento nunca basta: se confirma el estado real del dispositivo antes de actuar |
| Equipo que no arranca | Punto de restauración, copia, instalación de uno en uno y exclusión del firmware |
| Suplantación de la actualización de la app | Paquete firmado, con la clave pública dentro de la app y la privada solo en los secretos de GitHub. Sin firma válida no se instala |
| Volver a una versión antigua con fallos | La app solo acepta versiones más nuevas. Volver atrás es una acción tuya, con el instalador guardado |
| Privacidad | Sin telemetría. El inventario no sale del equipo, salvo lo que Windows Update necesita |

## Terminado significa

1. El prototipo del sprint está aprobado.
2. Pasan pruebas, `cargo clippy`, `cargo audit`, CodeQL y búsqueda de secretos.
3. `auditar.ps1` y `record-wiring.ps1 -Check` de mi laboratorio de diseño, sin hallazgos pendientes.
4. Revisado en navegador a 1280 y 375 px, con teclado, en claro y oscuro.
5. La versión anterior queda etiquetada y se puede volver a ella.
6. Notas de versión y backlog al día.

## PDCA de cada sprint

- **Planificar:** objetivo, amenazas nuevas y prototipo.
- **Hacer:** desarrollo en rama con revisión.
- **Verificar:** lista anterior y prueba en tu equipo.
- **Actuar:** lo aprendido pasa al backlog antes de abrir el siguiente.
