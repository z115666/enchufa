# Descargar e instalar drivers de fabricantes

Estudio de viabilidad, 22 de diciembre de 2026.

**Alcance aprobado el 22 de diciembre de 2026.**

**Conclusión:** viable con una lista cerrada de fabricantes, cada uno con su conector. No es viable «buscar en la web de cualquiera»: no hay una forma común de saber cuál es la versión correcta, y una búsqueda abierta es la vía por la que se cuela un driver falso.

## De dónde saldría cada driver

| Vía | Cubre | Automatizable | Decisión |
|---|---|---|---|
| Windows Update, opcionales incluidos | La mayoría de componentes | Sí, con su API documentada | Siempre la primera |
| Herramienta oficial del fabricante del PC (Dell Command Update y equivalentes) | Equipos de marca | Sí, si ofrece línea de comandos | Segunda |
| Herramienta oficial del componente (por ejemplo, el asistente de Intel, disponible en winget) | Intel y otros | Instalarla, sí. El resto lo hace ella | Tercera |
| Descarga directa de un fabricante conocido | Gráficas NVIDIA y AMD | Sí, pero con servicios sin contrato público, que pueden cambiar | Cuarta, conector a conector |
| Cualquier otro fabricante | Placas base, periféricos | No de forma fiable | Se abre su web oficial y lo descargas tú |

Si descargas tú el paquete, Enchufa puede comprobarlo e instalarlo con las mismas garantías.

## Cadena de seguridad

Cada paso tiene que salir bien para pasar al siguiente. No habrá un botón para saltárselo.

1. **Permiso.** Se muestra fabricante, versión, tamaño, dirección de descarga y licencia. Aceptas para ese driver.
2. **Origen.** HTTPS y dominio en la lista del conector, comprobado también en cada redirección.
3. **Descarga** en una carpeta donde solo puede escribir el servicio, para que nadie cambie el fichero entre la comprobación y la instalación.
4. **Integridad.** Hash del fabricante, si lo publica. La firma digital se exige siempre, con el certificado del fabricante esperado y sin revocar.
5. **Compatibilidad.** Se extrae el paquete, se valida la firma de su catálogo y se confirma que incluye el identificador exacto de tu dispositivo.
6. **Lista de vulnerables.** Se rechaza si está en la lista de Microsoft, aunque la firma sea válida.
7. **Versión.** Nunca una más antigua que la instalada, salvo para volver atrás.

## Disponibilidad: que el PC siga funcionando

1. **Antes:** copia del driver actual con `pnputil`, punto de restauración, espacio libre, corriente enchufada y ningún reinicio pendiente.
2. **Durante:** de uno en uno, solo el driver, con `pnputil` siempre que el paquete lo permita.
3. **Después:** el dispositivo responde, no hay código de error y, si es de red, hay conexión.
4. **Si falla:** vuelta automática a la copia.
5. **Si el PC se reinicia a mitad:** al arrancar se lee el diario de la operación y se termina o se deshace.
6. **Los 7 días siguientes:** se vigilan los eventos. Si aparecen fallos nuevos, se propone volver atrás.

### Qué está construido y probado

Desde la 0.6.0, Enchufa instala los drivers que ofrece Windows Update. El orden de los pasos está en [`motor/src/cambio.rs`](../motor/src/cambio.rs), lo que toca Windows en [`acciones/src/drivers.rs`](../acciones/src/drivers.rs) y la descarga en [`acciones/src/wu.rs`](../acciones/src/wu.rs).

Cada subida fabrica cuatro drivers firmados en una máquina de GitHub, crea un dispositivo de prueba y comprueba que:

- un driver que no arranca se retira solo y vuelve el anterior, sin dejar rastro;
- uno que funciona se queda puesto, y se puede volver atrás a petición;
- si Windows no acepta el cambio, se dice y no se toca nada;
- tras un corte justo después de instalar uno malo, vuelve el anterior desde la copia, aunque Windows ya no lo tenga;
- si Windows prefiere otro driver malo que ya tenía guardado, se impone la copia sin borrar lo que no puso Enchufa;
- Windows Update descarga e instala de verdad una actualización elegida.

Falta verlo con un driver de fabricante en un dispositivo real, y con puntos de restauración, que las máquinas de GitHub no tienen.

### El proceso con permisos

La ventana nunca tiene permisos de administrador. Para cambiar un driver se abre un segundo proceso, que:

- solo admite tres órdenes: cambiar, recuperar y volver. Recibe el identificador de la actualización y vuelve a buscar por su cuenta el driver y el dispositivo;
- escribe el diario y las copias en una carpeta de `ProgramData` en la que solo escriben los administradores. Si la ha creado otro usuario, no la usa;
- pregunta a Windows dónde están sus carpetas, sin fiarse de variables de entorno;
- no puede ejecutarse dos veces a la vez.

Riesgo conocido: Enchufa se instala para un solo usuario, así que un programa malicioso que ya corra con esa cuenta podría sustituir `enchufa.exe` y esperar a que aceptes el aviso. Es común a todos los programas instalados así. Se reduce con la firma de código, que hará que Windows enseñe el editor.

### El punto de restauración no basta

- Windows omite crear uno nuevo si ya hay otro de las últimas 24 horas, y aun así responde que todo ha ido bien. Hay que comprobar que existe de verdad.
- Falla si la protección del sistema está desactivada. En ese caso se avisa y se pide permiso para activarla.

Por eso la red principal es la copia del driver, y el punto de restauración es la segunda.

## Placas Gigabyte

- Vía: Windows Update primero. Para lo demás, se abre la página oficial de la placa, el usuario descarga y Enchufa comprueba e instala.
- No se usa GIGABYTE Control Center como intermediario: no hemos encontrado una línea de comandos documentada, y también ofrece BIOS y firmware, que están fuera.
- Aviso prioritario: `GVCIDrv64.sys` y `gdrv3.sys`, incluidos en Control Center 26.03.31.01 y anteriores, son vulnerables. Corregido en 26.08.28.01. También es vulnerable `gdrv.sys`, de APP Center anterior a 19.0227.1.
- La regla debe mirar la versión o el hash, no solo el nombre del fichero: la versión corregida puede conservar el nombre.

## Riesgos que quedan

| Riesgo | Qué se hace |
|---|---|
| El fabricante cambia su web y el conector se rompe | El conector se desactiva y se abre la web. Nunca se adivina una dirección |
| Condiciones de uso del fabricante | Se revisan una a una antes de activar su conector. No se redistribuye ningún driver |
| Instaladores que añaden programas | Se extrae solo el driver. Si no se puede, se avisa |
| Un driver firmado y legítimo que funciona mal | Vuelta atrás y vigilancia |
| Driver de red que deja sin conexión | La copia está en el disco: volver atrás no necesita internet |
| Drivers de almacenamiento | Pueden impedir el arranque. Quedan fuera de esta función |
| BIOS y firmware | Fuera. Solo aviso y enlace |

## Orden propuesto

1. **Sprint 3:** Windows Update con toda la cadena de disponibilidad.
2. **Sprint 4:** «Comprueba e instala este paquete que he descargado», con toda la cadena de seguridad.
3. **Sprint 5:** primer conector con descarga, NVIDIA, si sus condiciones lo permiten. Se prueba en máquina virtual y después en un equipo real.
4. **Después:** un conector por sprint, según los equipos en los que se use.

## Fuentes

- [Frecuencia de los puntos de restauración](https://learn.microsoft.com/en-us/windows/win32/api/srrestoreptapi/nf-srrestoreptapi-srsetrestorepointa)
- [Catálogos y firmas digitales](https://technet.microsoft.com/en-us/ff537872(v=vs.96))
- [SetupVerifyInfFile](https://learn.microsoft.com/windows/win32/api/setupapi/nf-setupapi-setupverifyinffilew)
- [Lista de drivers vulnerables de Microsoft](https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/design/microsoft-recommended-driver-block-rules)
- [Estrategias de actualización de Dell](https://www.dell.com/support/manuals/en-au/command-update/dell_update_strategies)
- [Aviso de seguridad de Gigabyte, 21 de septiembre de 2026](https://www.gigabyte.com/security/security-advisory/2454)
- [CVE-2019-7630](https://tenable.com/cve/CVE-2019-7630)
