# Trazabilidad de cada instalación

Pedido por Alberto el 23 de diciembre de 2026, tras una prueba real: el instalador de GIGABYTE Control Center se cerró y la versión no cambió.

**Regla:** que un instalador se cierre no prueba nada. Una operación solo está hecha cuando Windows enseña la versión esperada.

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
| Hecho y comprobado | Windows enseña la versión esperada o una posterior |
| No se ha instalado | Pasó el plazo, o se reinició y sigue la de antes |
| Ha cambiado, pero no a la versión esperada | Hay otra distinta |
| El programa ya no está | Ha desaparecido |

Tras reiniciar, la comprobación se hace al abrir Enchufa. Se pide **Reiniciar** y no **Apagar** porque, con el inicio rápido de Windows, apagar no completa los cambios pendientes.

## Dónde se ve

- Un aviso arriba, una sola vez por resultado.
- En **Diario**, «Lo que he instalado», con todos los pasos.
- En el informe que se guarda.

## Límites

- El registro es del propio usuario: sirve para saber qué pasó, no como prueba ante terceros.
- Windows a veces apunta cambios de otros programas a la vez. En ese caso puede pedir un reinicio que no hacía falta.
