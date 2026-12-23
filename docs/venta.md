# Dónde vender Enchufa

Estudio del 23 de diciembre de 2026. Las condiciones cambian: hay que releerlas antes de contratar nada. No es asesoría legal ni fiscal.

## Propuesta

Dos ediciones con el mismo motor:

| | Web propia | Microsoft Store |
|---|---|---|
| Revisar, explicar, buscar drivers | Sí | Sí |
| Instalar drivers y programas de terceros | Sí | Solo si Microsoft lo acepta por escrito |
| Firma del programa | La pagamos | La pone la Store si va en MSIX |
| Actualizaciones | Las de la app | Las de la Store |
| Confianza al descargar | Hay que ganársela | Ya la tiene |

La web es la edición completa. La Store da visibilidad y no depende de que acepten la instalación.

## Quién puede cobrar en la web

| Servicio | Qué dice | Conclusión |
|---|---|---|
| [Stripe Managed Payments](https://docs.stripe.com/payments/managed-payments/eligibility) | Admite negocios en España y software descargable. Se encarga del IVA. No admite soporte técnico prestado por personas. Revisa cada negocio | Primera opción. Preguntar antes |
| [Paddle](https://www.paddle.com/help/start/intro-to-paddle/what-am-i-not-allowed-to-sell-on-paddle) | Prohíbe «System Health Products» y restringe el software que promete mejorar el rendimiento o la seguridad de un equipo | Descartado salvo permiso escrito |
| Polar | Admite software y claves de licencia, con derecho a rechazar | Reserva. Falta leer sus condiciones completas |
| Lemon Squeezy | Deja de procesar pagos el 31 de marzo de 2027 | Descartado |

La [lista de negocios restringidos de Stripe](https://stripe.com/legal/restricted-businesses) no nombra los actualizadores de drivers. Prohíbe el soporte técnico remoto sospechoso.

## El riesgo que comparten la web y la Store

Microsoft Defender puede marcar como no deseado un programa que ([criterios](https://learn.microsoft.com/en-us/defender-xdr/criteria)):

- exagera sobre la salud del equipo;
- alarma y pide pagar para arreglar lo que dice haber encontrado;
- ofrece instalar software de otra empresa que no necesita para funcionar.

Por eso «diagnóstico gratis y arreglo de pago» es el modelo más expuesto, aunque sea honesto. Reglas para Enchufa:

1. No se pide dinero junto a un fallo, ni se cuentan fallos para vender.
2. La app dice siempre cómo arreglarlo sin pagar: Windows Update o la web del fabricante.
3. Nunca se ofrece un programa que el usuario no tenga ya instalado.
4. Cada versión se envía a Microsoft para su análisis antes de publicarla.

## Modelo de cobro

Aprobado por Alberto el 23 de diciembre de 2026: **pago único con 14 días de prueba completa, sin ser agresivos**, una tabla clara de lo gratuito y lo de pago, y el código a la vista para auditarlo.

Reparto aprobado el mismo día, con **14 días** de prueba:

| | Gratis, para siempre | Completa, pago único |
|---|---|---|
| Revisar drivers, USB y registros | Sí | Sí |
| Explicar cada fallo y cómo arreglarlo a mano | Sí | Sí |
| Avisar de drivers nuevos y vulnerables | Sí | Sí |
| Guardar el informe | Sí | Sí |
| Actualizaciones de seguridad de Enchufa | Sí | Sí |
| Deshacer lo que Enchufa haya instalado | Sí | Sí |
| Instalar drivers con copia y vuelta atrás | Durante la prueba | Sí |
| Vigilar en segundo plano y reparar | Durante la prueba | Sí |

Cómo se ofrece:

- La prueba no pide tarjeta ni cuenta.
- Al terminar, un solo aviso. Después, la tabla queda en Ajustes y no vuelve a salir sola.
- Sin cuentas atrás, sin descuentos que caducan y sin precio junto a un fallo.
- Se dice «código a la vista» o «auditable», nunca «código abierto» o «software libre»: la licencia es privativa.
- Con el código público, alguien con conocimientos puede saltarse el pago. Se acepta: ocultarlo quitaría el argumento de confianza.

## Gastos conocidos

- Firma para la web: el servicio de Microsoft para particulares [solo está en EE. UU. y Canadá](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options). Un certificado de Certum para particulares ronda los 100 a 210 € al año.
- Dominio y página.
- Comisión del cobro.
- Alta y obligaciones fiscales en España: consultarlo con un asesor antes de la primera venta.

## Lo que falta por saber

- Si Microsoft admite en la Store la edición que instala (políticas 10.2.3 y 10.2.4, en [tienda.md](tienda.md)).
- Si Stripe acepta Enchufa y qué comisión total aplica.
- Qué se hace con las descargas gratuitas de GitHub cuando haya versión de pago.
