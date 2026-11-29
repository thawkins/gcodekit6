# Administrador de dispositivos

En el Administrador de dispositivos, usted crea y mantiene los **perfiles de dispositivo** (las definiciones de su máquina), incluyendo información de conexión, límites de viaje y capacidades.

Un *perfil de dispositivo* es independiente de la conexión activa de la máquina: es un registro guardado que se puede reutilizar y compartir.

## Panel izquierdo: lista de dispositivos
- **Buscar** filtra los perfiles por nombre/descripción.
- El perfil activo (el elegido con **Establecer como activo**) muestra un distintivo **Activo**.
- **Agregar dispositivo** crea un nuevo perfil.

## Panel derecho: editar pestañas
Los perfiles de dispositivo se editan mediante cuatro pestañas: General, Conexión, Dimensiones, Capacidades.

### Botones de acción
- **Guardar** - Guarda los cambios en el perfil del dispositivo.
- **Cancelar** - Descarta los cambios y cierra el formulario de edición.
- **Eliminar** - Elimina el perfil del dispositivo (con confirmación).
- **Sincronizar desde el dispositivo** - Actualiza la información del dispositivo conectado (solo se habilita cuando está conectado). Esta información muestra:
- Dimensiones máximas de recorrido desde $130, $131, $132 (recorrido máximo en X/Y/Z).
- Velocidad máxima del husillo desde $30.
- Capacidad del modo láser desde $32.
- Información de la versión del firmware.
- **Establecer como activo** - Establece este perfil como el dispositivo predeterminado.

### Conexión
Configurar cómo acceder al controlador:
- Tipo de conexión: Serie, TCP/IP o WebSocket.
- Puerto serie y velocidad de transmisión.
- Host/puerto TCP (TCP/IP y WebSocket).
- Tiempo de espera de conexión.
- **Reconexión automática**: si la conexión se pierde, la aplicación intenta reabrirla hasta 10 veces, esperando 1 s, 2 s y después 5 s entre intentos.

### Dimensiones (límites de recorrido)
Establecer los límites de recorrido de la máquina (X/Y/Z mín./máx.). Estas funciones se utilizan en toda la aplicación para:
- Superposiciones de límites del visualizador
- Comportamientos de ajuste al dispositivo del diseñador
- Comprobaciones de integridad de CAM
- El límite del desplazamiento continuo (máx. - mín.) y la lectura de Límites de la máquina (mín. - máx.) en Control de la máquina, hasta que el controlador informa $130-$132

### Capacidades
Habilite las funciones que afectan a la interfaz de usuario y las trayectorias de la herramienta:
- **Tiene husillo** -> habilita los campos de potencia del husillo y velocidad máxima del husillo
- **Tiene láser** -> habilita los campos de potencia del láser
- Compatibilidad con refrigerante (si su controlador/máquina lo utiliza)
- **Desplazamiento** -> **Paso de desplazamiento** y **Avance de desplazamiento**: el paso y el avance con los que empieza Control de la máquina para esta máquina (por defecto 1 mm y 1000 mm/min). Los valores de la antigua página Preferencias > Máquina se copian una vez en el perfil activo, solo donde aún tiene los valores por defecto

## Consejos para el flujo de trabajo
- Mantenga un perfil marcado como **Activo** como su máquina predeterminada.
- En el primer inicio, y siempre que el archivo de perfiles no indique ningún perfil activo al iniciar la aplicación, se activa un perfil (el nuevo perfil predeterminado en el primer inicio; si no, el primero por nombre) y el aviso **Elegir un perfil de dispositivo** pregunta cuál es el suyo: **Establecer como activo** activa el perfil elegido, **Abrir el Administrador de dispositivos** abre esta página para crear o editar uno y **Ahora no** mantiene ese perfil durante esta sesión. El aviso aparece una vez por inicio.
- Utilice nombres descriptivos (p. ej., «Shapeoko 4 XL (GRBL)» o «Plataforma de diodo láser»).
- Si cambia el recorrido físico, actualice los límites inmediatamente para que las previsualizaciones sigan siendo precisas.
- **Configuración rápida:** Conéctese a su dispositivo, cree un nuevo perfil y, a continuación, utilice **Sincronizar desde el dispositivo** para completar automáticamente las dimensiones y capacidades desde la configuración del controlador.

## Relacionado
- [Configuración del dispositivo](help:device_config)
- [Control de la máquina](help:machine_control)
- [Visualizador](help:visualizer)
- [Índice](help:index)


