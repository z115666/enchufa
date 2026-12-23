# Trazabilidad de cada instalación

Pedido por Alberto el 23 de diciembre de 2026, tras una prueba real: el instalador de GIGABYTE Control Center se cerró y la versión no cambió.

**Regla:** que un instalador se cierre no prueba nada. Una operación solo está hecha cuando Windows enseña la versión esperada.

## Qué versión se espera

El número del paquete no es el del programa. El paquete `GCC_26.12.14.01` lleva dentro 19 módulos, y el Control Center que trae es la 26.11.17.01. La 0.5.0 esperaba el número del paquete y daba por fallida una instalación correcta. Desde la 0.5.1:

1. Lee la lista de módulos del instalador, sin ejecutarlo. Es una cabecera de unos 60 KB.
2. La compara con lo instalado, módulo a módulo. Los que no están instalados no cuentan: dependen del equipo.
3. Si ya está todo, dice «No hace falta instalarlo» y no ofrece el botón.
4. Si no puede leerla, lo avisa antes, y al terminar no da por fallido lo que no puede confirmar.

## Qué se apunta

| Momento | Dato |
|---|---|
| Antes de lanzar | Versión instalada y esperada, archivo, firmante, huella SHA-256, origen, reinicios ya pendientes |
| Al dar permiso | Hora |
| Al cerrarse el instalador | Hora y código de salida, o por qué no se abrió |
| Si hay que reiniciar | Hora, y la del siguiente arranque |
| Al comprobar | Versión que enseña Windows |

Se escribe **antes** de lanzar nada. Si no se puede escribir, no se instala.

## Resultados

| Resultado | Cuándo |
|---|---|
| Instalando | El instalador sigue abierto |
| Compruebo si se ha instalado | Se cerró y la versión no ha cambiado. Se mira cada 5 segundos durante 15 minutos |
| Falta reiniciar el PC | Lo pide el instalador (códigos 3010 y 1641) o Windows ha apuntado cambios nuevos para el arranque |
| Hecho y comprobado | Windows enseña la versión esperada, o una posterior, en todos los módulos |
| No se ha instalado | Pasó el plazo, o se reinició y sigue la de antes |
| Se ha instalado a medias | Unos módulos han cambiado y otros no |
| No puedo confirmarlo | No se sabe qué versión traía el paquete |
| El programa ya no está | Ha desaparecido |

Tras reiniciar, la comprobación se hace al abrir Enchufa. Se pide **Reiniciar** y no **Apagar** porque, con el inicio rápido de Windows, apagar no completa los cambios pendientes.

## Dónde se ve

- Un aviso arriba, una sola vez por resultado.
- En **Diario**, «Lo que he instalado», con todos los pasos.
- En el informe que se guarda.

## Límites

- El registro es del propio usuario: sirve para saber qué pasó, no como prueba ante terceros.
- Windows a veces apunta cambios de otros programas a la vez. En ese caso puede pedir un reinicio que no hacía falta.
