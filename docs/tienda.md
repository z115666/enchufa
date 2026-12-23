# Microsoft Store: qué condiciona

Revisado el 23 de diciembre de 2026 con las [políticas 7.20](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies). Hay que volver a mirarlas antes de enviar.

## Riesgo principal

- **10.2.4:** en general no se admite depender de drivers o servicios que no sean de Microsoft, salvo excepción caso a caso. Enchufa no trae ni necesita ninguno, pero instalará los de otros, y un revisor puede verlo como un incumplimiento.
- **10.2.3:** no se puede ofrecer software de terceros que no mejore la función del producto. Afecta a actualizar programas como GIGABYTE Control Center.
- **Consecuencia:** consultar a Microsoft antes de invertir en el tráiler. Si no lo admite, la edición de la Store diagnostica y busca, y manda a Windows Update o a la web del fabricante para instalar.

## Formato

- **MSIX, preferido:** la Store lo firma y lo aloja sin coste. Hay que probar en él la lectura del registro y de los eventos, el lanzamiento de instaladores y los permisos.
- **EXE o MSI:** exige firma propia de una entidad reconocida e instalación silenciosa.
- En la Store, las actualizaciones las pone la Store: el botón propio se desactiva en esa edición.

## Requisitos

- Política de privacidad publicada (10.5.1).
- Textos, capturas y tráiler fieles a lo que hace la app (10.1.1). Nada de prometer que «acelera el PC».
- Experiencia equivalente en cada idioma declarado (10.7).
- Nombre único y sin marcas ajenas. Comprobar que «Enchufa» está libre.
- Permiso para cada cambio en Windows y desinstalación limpia (10.2.8 y 10.2.7).
- Música, voces y tipografías del tráiler con licencia (11.2).

## QA antes de enviar

| Ámbito | Casos |
|---|---|
| Windows | 10 22H2 y 11, cuenta normal y administrador |
| Idioma | Windows en español e inglés, y uno sin traducir: debe salir en inglés |
| Pantalla | 100, 150 y 200 %, claro, oscuro y alto contraste |
| Equipo | Sobremesa Gigabyte, un portátil Dell o Lenovo, uno con Intel y uno con gráfica AMD |
| Accesibilidad | Solo teclado y Narrador |
| Situaciones | Sin internet, sin permisos, registros vacíos, disco lleno, corte a mitad de instalación |
| Seguridad | Paquete alterado, firma ajena, origen falso, versión antigua |
| Convivencia | AVG y Microsoft Defender |
| Ciclo de vida | Instalar, actualizar, volver atrás y desinstalar sin dejar restos |
