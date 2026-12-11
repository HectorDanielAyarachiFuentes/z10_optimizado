# EVGA Z10 Optimizado (Portable)

Paquete portable y optimizado para el teclado **EVGA Z10** en Windows. Reúne la aplicación **EVGA Unleash Keyboard Tuning Utility** traducida al español junto con un controlador personalizado para la pantalla **LCD (160×32 px)** del teclado que muestra reloj, fecha y métricas del sistema en tiempo real.

---

## ¿Qué hace esta aplicación?

1. **Controlador LCD personalizado (`lcd/z10_lcd.pyw`)**
   - Renderiza información en la pantalla LCD de **160×32 px** del teclado EVGA Z10:
     - **Reloj grande** y **fecha en español**.
     - **Métricas del sistema**: uso de CPU (`%`), temperatura y uso de GPU, uso de RAM (`%`) y actividad de red.
   - **Estilos visuales configurables** desde `lcd/z10_config.json` o desde el menú de la bandeja del sistema (por defecto `classic`).
   - **Modo automático para juegos** (`auto_game`): detecta juegos en pantalla completa y cambia automáticamente al estilo de juego configurado (por defecto `stealth_cyber`).
   - **Icono en la bandeja del sistema (Z10)**:
     - **Doble clic**: abre EVGA Unleash.
     - **Clic derecho**: cambiar estilo del LCD, activar/desactivar cambio automático al abrir juegos, abrir EVGA Unleash, refrescar LCD o salir.
   - **Python portable incluido** (`lcd/runtime/`): funciona sin necesidad de instalar Python en el sistema.

2. **EVGA Unleash portable en español (`app/`)**
   - Incluye `EVGA.exe`, `hid.exe` (necesario para teclas macro `E1–E7` e iluminación), DLLs, skins y la traducción al español en `app/Lan/Skin_Spanish.ini`.

3. **Configuración portable en un clic (`Configurar_en_esta_PC.bat`)**
   - Permite copiar o mover toda la carpeta a cualquier PC o ruta y dejarla lista sin requerir permisos de administrador ni Python instalado:
     - Crea las carpetas necesarias en `%APPDATA%\EVGA\GamingKeyboard`.
     - Desbloquea archivos copiados (`Unblock-File`).
     - Actualiza el acceso directo `EVGA Z10 Optimizado.lnk`.
     - Registra el inicio automático en Windows para `Z10_LCD_Optimizado` (y opcionalmente `hid.exe`).
     - Inicia los servicios de inmediato.

---

## Estructura del proyecto

```text
z10 optimizado/
├── Configurar_en_esta_PC.bat   # Configura accesos directos, AppData e inicio automático
├── EVGA Z10 Optimizado.lnk     # Acceso directo unificado (LCD + hid.exe + EVGA Unleash)
├── LEEME.txt                   # Guía rápida incluida en el paquete
├── app/                        # EVGA Unleash portable, DLLs, skins e idiomas
│   ├── EVGA.exe
│   ├── hid.exe
│   └── Lan/Skin_Spanish.ini    # Traducción al español
├── lcd/                        # Controlador LCD y runtime portable
│   ├── z10_lcd.pyw             # Lógica del LCD (160x32 px), métricas y bandeja
│   ├── z10_config.json         # Configuración de estilo y modo juego
│   ├── iniciar_lcd.bat         # Lanza z10_lcd.pyw sin consola usando el runtime portable
│   └── runtime/                # Python portable aislado
├── herramientas/
│   └── instalar_espanol_admin.bat  # (Opcional, Admin) Para instalaciones previas en Program Files (x86)
├── instalador/
│   └── EVGA_Z10_Setup.exe      # Instalador base de EVGA Z10
└── respaldo/                   # Copias .bak originales e idiomas sin uso
```

---

## Instalación y uso rápido

1. Copia la carpeta completa a la ubicación deseada.
2. Ejecuta **`Configurar_en_esta_PC.bat`** (doble clic).
3. Si abres `app\EVGA.exe` por primera vez en otra PC:
   - Cambia el idioma a **Español** si aparece en inglés.
   - En la pestaña **GESTOR LCD → APLICACIÓN**, selecciona **`Z10 LCD OPTIMIZADO`** y pulsa **APPLY** para evitar que `hid.exe` sobrescriba el reloj y las estadísticas del LCD.
4. También puedes iniciar únicamente el controlador del LCD ejecutando `lcd\iniciar_lcd.bat` o abrir la interfaz con `app\EVGA.exe`.
