/* RGBit Frontend — Offline WebView2 UI */
(function () {
  'use strict';

  const EFFECTS = [
    { id: 'Static', name: 'Static', icon: '/asus/fx_static.svg', hasColor: true, hasSpeed: false },
    { id: 'Breathing', name: 'Breathing', icon: '/asus/fx_breathing.svg', hasColor: true, hasSpeed: true },
    { id: 'Spectrum', name: 'Color Cycle', icon: '/asus/fx_colorcycle.svg', hasColor: false, hasSpeed: true },
    { id: 'Wave', name: 'Rainbow', icon: '/asus/fx_rainbow.svg', hasColor: false, hasSpeed: true },
    { id: 'StarryNight', name: 'Starry Night', icon: '/asus/fx_starrynight.svg', hasColor: true, hasSpeed: true },
    { id: 'Comet', name: 'Comet', icon: '/asus/fx_comet.svg', hasColor: true, hasSpeed: true },
    { id: 'FlashDash', name: 'Flash & Dash', icon: '/asus/fx_flashanddash.svg', hasColor: true, hasSpeed: true },
    { id: 'Strobe', name: 'Strobing', icon: '/asus/fx_strobing.svg', hasColor: true, hasSpeed: true },
    { id: 'Fade', name: 'Fade', icon: '/asus/fx_colorcycle.svg', hasColor: false, hasSpeed: true },
    { id: 'Off', name: 'Off', icon: '/asus/icn_disable.svg', hasColor: false, hasSpeed: false },
  ];

  const AURA_PRESETS = [
    { name: 'Crimson', effect: 'Static', color: [230, 0, 46], speed: 2, icon: '/asus/fx_static.svg', meta: 'Static · Deep Red', grad: 'linear-gradient(90deg,#9e0b22,#e6002e,#ff4d6a)' },
    { name: 'Cyberpunk', effect: 'Comet', color: [255, 32, 148], speed: 3, icon: '/asus/fx_cyberpunk.svg', meta: 'Comet · Neon Magenta', grad: 'linear-gradient(90deg,#ff1e8c,#9333ea,#00d2ff)' },
    { name: 'Interstellar', effect: 'StarryNight', color: [72, 130, 255], speed: 2, icon: '/asus/fx_interstellar.svg', meta: 'Starry Night · Deep Blue', grad: 'linear-gradient(90deg,#1e3a8a,#4882ff,#38bdf8)' },
    { name: 'Sunset', effect: 'Breathing', color: [255, 102, 42], speed: 2, icon: '/asus/fx_sunset.svg', meta: 'Breathing · Warm Amber', grad: 'linear-gradient(90deg,#e11d48,#ff662a,#f59e0b)' },
    { name: 'Haze', effect: 'Fade', color: [168, 85, 247], speed: 1, icon: '/asus/fx_haze.svg', meta: 'Fade · Soft Violet', grad: 'linear-gradient(90deg,#6366f1,#a855f7,#ec4899)' },
    { name: 'Matrix', effect: 'Comet', color: [0, 224, 118], speed: 3, icon: '/asus/fx_matrix.svg', meta: 'Comet · Phosphor Green', grad: 'linear-gradient(90deg,#065f46,#00e076,#6ee7b7)' },
    { name: 'Amber', effect: 'Static', color: [229, 160, 13], speed: 2, icon: '/asus/fx_static.svg', meta: 'Static · Warm Gold', grad: 'linear-gradient(90deg,#92400e,#e5a00d,#fbbf24)' },
    { name: 'Aurora', effect: 'Wave', color: [0, 210, 255], speed: 2, icon: '/asus/fx_rainbow.svg', meta: 'Rainbow · Full Spectrum', grad: 'linear-gradient(90deg,#ef4444,#f59e0b,#22c55e,#06b6d4,#8b5cf6)' },
  ];

  const BRAND_COLORS = {
    'ASUS ROG': '#E6002E',
    'ASUS TUF': '#E5A00D',
    'ASUS': '#0070FF',
    'Razer': '#00E055',
    'Logitech': '#00B8FC',
    'Corsair': '#FACC15',
    'SteelSeries': '#FF5500',
    'Keychron': '#FF6B35',
    'HyperX': '#E11D48',
    'Glorious': '#F97316',
    'Wooting': '#FBBF24',
    'Ducky': '#38BDF8',
    'Cooler Master': '#A855F7',
    'NZXT': '#8B5CF6',
    'Lian Li': '#06B6D4',
    'MSI': '#DC2626',
    'Gigabyte': '#FF6600',
    'ASRock': '#22C55E',
    'G.Skill': '#E6002E',
    'Kingston': '#EF4444',
    'Crucial': '#3B82F6',
    'NVIDIA': '#76B900',
    'AMD': '#ED1C24',
    'WLED': '#06B6D4',
    'Govee': '#3B82F6',
    'LIFX': '#A855F7',
    'Yeelight': '#F59E0B',
    'Art-Net': '#38BDF8',
    'sACN': '#14B8A6',
    'Redragon': '#EF4444',
    'Royal Kludge': '#6366F1',
    'ELK-BLEDOM': '#22C55E',
    'MELK': '#22C55E',
    'Triones': '#10B981',
    'MagicHome': '#14B8A6',
    'DIY Serial': '#F59E0B',
  };

  const BRAND_PRESETS = [
    'ASUS ROG', 'ASUS TUF', 'ASUS', 'Razer', 'Logitech', 'Corsair', 'SteelSeries',
    'Keychron', 'HyperX', 'Glorious', 'Wooting', 'Ducky', 'Redragon', 'Royal Kludge',
    'Cooler Master', 'NZXT', 'Lian Li', 'MSI', 'Gigabyte', 'ASRock', 'G.Skill', 'Kingston',
    'Crucial', 'NVIDIA', 'AMD', 'WLED', 'Govee', 'LIFX', 'Yeelight', 'Art-Net', 'sACN',
    'DIY Serial', 'Custom',
  ];

  const KIND_OPTIONS = [
    ['Keyboard', 'Keyboard'], ['Mouse', 'Mouse'], ['Headset', 'Headset'],
    ['Motherboard', 'Motherboard'], ['Ram', 'Memory'], ['Gpu', 'GPU'],
    ['LightStrip', 'Light Strip'], ['Fan', 'Fan'], ['Controller', 'Controller'],
    ['Accessory', 'Accessory'],
  ];

  const VISUAL_OPTIONS = [
    ['auto', 'Auto'], ['minimal', 'Lightbar'], ['keyboard', 'Keyboard'], ['mouse', 'Mouse'],
    ['headset', 'Headset'], ['gpu', 'GPU'], ['motherboard', 'Motherboard'], ['ram', 'Memory'],
    ['strip', 'Light Strip'], ['fan', 'Fan'], ['controller', 'Controller'], ['accessory', 'Accessory'],
  ];

  const SWATCHES = [
    [255, 255, 255], [230, 0, 46], [229, 160, 13], [0, 224, 118], [0, 198, 255], [72, 118, 255],
  ];

  /* 68-key ROG Falchion Ace US layout: led code (c), remap code (r), label (l), x, y, w */
  const FALCHION_KEYS = [
    { c: 0x00, r: 0x6e, l: 'Esc', x: 0, y: 0, w: 1 }, { c: 0x08, r: 2, l: '1', x: 1, y: 0, w: 1 },
    { c: 0x10, r: 3, l: '2', x: 2, y: 0, w: 1 }, { c: 0x18, r: 4, l: '3', x: 3, y: 0, w: 1 },
    { c: 0x20, r: 5, l: '4', x: 4, y: 0, w: 1 }, { c: 0x28, r: 6, l: '5', x: 5, y: 0, w: 1 },
    { c: 0x30, r: 7, l: '6', x: 6, y: 0, w: 1 }, { c: 0x38, r: 8, l: '7', x: 7, y: 0, w: 1 },
    { c: 0x40, r: 9, l: '8', x: 8, y: 0, w: 1 }, { c: 0x48, r: 10, l: '9', x: 9, y: 0, w: 1 },
    { c: 0x50, r: 11, l: '0', x: 10, y: 0, w: 1 }, { c: 0x58, r: 0x0c, l: '-', x: 11, y: 0, w: 1 },
    { c: 0x60, r: 0x0d, l: '=', x: 12, y: 0, w: 1 }, { c: 0x68, r: 0x0f, l: 'Bksp', x: 13, y: 0, w: 2 },
    { c: 0x70, r: 0x4b, l: 'Ins', x: 15, y: 0, w: 1 },

    { c: 0x01, r: 0x10, l: 'Tab', x: 0, y: 1, w: 1.5 }, { c: 0x09, r: 0x11, l: 'Q', x: 1.5, y: 1, w: 1 },
    { c: 0x11, r: 0x12, l: 'W', x: 2.5, y: 1, w: 1 }, { c: 0x19, r: 0x13, l: 'E', x: 3.5, y: 1, w: 1 },
    { c: 0x21, r: 0x14, l: 'R', x: 4.5, y: 1, w: 1 }, { c: 0x29, r: 0x15, l: 'T', x: 5.5, y: 1, w: 1 },
    { c: 0x31, r: 0x16, l: 'Y', x: 6.5, y: 1, w: 1 }, { c: 0x39, r: 0x17, l: 'U', x: 7.5, y: 1, w: 1 },
    { c: 0x41, r: 0x18, l: 'I', x: 8.5, y: 1, w: 1 }, { c: 0x49, r: 0x19, l: 'O', x: 9.5, y: 1, w: 1 },
    { c: 0x51, r: 0x1a, l: 'P', x: 10.5, y: 1, w: 1 }, { c: 0x59, r: 0x1b, l: '[', x: 11.5, y: 1, w: 1 },
    { c: 0x61, r: 0x1c, l: ']', x: 12.5, y: 1, w: 1 }, { c: 0x69, r: 0x1d, l: '\\', x: 13.5, y: 1, w: 1.5 },
    { c: 0x71, r: 0x4c, l: 'Del', x: 15, y: 1, w: 1 },

    { c: 0x02, r: 0x1e, l: 'Caps', x: 0, y: 2, w: 1.75 }, { c: 0x0a, r: 0x1f, l: 'A', x: 1.75, y: 2, w: 1 },
    { c: 0x12, r: 0x20, l: 'S', x: 2.75, y: 2, w: 1 }, { c: 0x1a, r: 0x21, l: 'D', x: 3.75, y: 2, w: 1 },
    { c: 0x22, r: 0x22, l: 'F', x: 4.75, y: 2, w: 1 }, { c: 0x2a, r: 0x23, l: 'G', x: 5.75, y: 2, w: 1 },
    { c: 0x32, r: 0x24, l: 'H', x: 6.75, y: 2, w: 1 }, { c: 0x3a, r: 0x25, l: 'J', x: 7.75, y: 2, w: 1 },
    { c: 0x42, r: 0x26, l: 'K', x: 8.75, y: 2, w: 1 }, { c: 0x4a, r: 0x27, l: 'L', x: 9.75, y: 2, w: 1 },
    { c: 0x52, r: 0x28, l: ';', x: 10.75, y: 2, w: 1 }, { c: 0x5a, r: 0x29, l: "'", x: 11.75, y: 2, w: 1 },
    { c: 0x6a, r: 0x2b, l: 'Enter', x: 12.75, y: 2, w: 2.25 }, { c: 0x72, r: 0x55, l: 'PgUp', x: 15, y: 2, w: 1 },

    { c: 0x03, r: 0x2c, l: 'Shift', x: 0, y: 3, w: 2.25 }, { c: 0x13, r: 0x2e, l: 'Z', x: 2.25, y: 3, w: 1 },
    { c: 0x1b, r: 0x2f, l: 'X', x: 3.25, y: 3, w: 1 }, { c: 0x23, r: 0x30, l: 'C', x: 4.25, y: 3, w: 1 },
    { c: 0x2b, r: 0x31, l: 'V', x: 5.25, y: 3, w: 1 }, { c: 0x33, r: 0x32, l: 'B', x: 6.25, y: 3, w: 1 },
    { c: 0x3b, r: 0x33, l: 'N', x: 7.25, y: 3, w: 1 }, { c: 0x43, r: 0x34, l: 'M', x: 8.25, y: 3, w: 1 },
    { c: 0x4b, r: 0x35, l: ',', x: 9.25, y: 3, w: 1 }, { c: 0x53, r: 0x36, l: '.', x: 10.25, y: 3, w: 1 },
    { c: 0x5b, r: 0x37, l: '/', x: 11.25, y: 3, w: 1 }, { c: 0x63, r: 0x39, l: 'Shift', x: 12.25, y: 3, w: 1.75 },
    { c: 0x6b, r: 0x53, l: 'Up', x: 14, y: 3, w: 1 }, { c: 0x73, r: 0x56, l: 'PgDn', x: 15, y: 3, w: 1 },

    { c: 0x04, r: 0x3a, l: 'Ctrl', x: 0, y: 4, w: 1.3 }, { c: 0x0c, r: 0x3b, l: 'Win', x: 1.3, y: 4, w: 1.3 },
    { c: 0x14, r: 0x3c, l: 'Alt', x: 2.6, y: 4, w: 1.3 }, { c: 0x34, r: 0x3d, l: 'Space', x: 3.9, y: 4, w: 5.2 },
    { c: 0x4c, r: 0x3e, l: 'Alt', x: 9.1, y: 4, w: 1.3 }, { c: 0x54, r: 0, l: 'Fn', x: 10.4, y: 4, w: 1.3 },
    { c: 0x5c, r: 0x40, l: 'Ctrl', x: 11.7, y: 4, w: 1.3 }, { c: 0x64, r: 0x4f, l: 'Left', x: 13, y: 4, w: 1 },
    { c: 0x6c, r: 0x54, l: 'Down', x: 14, y: 4, w: 1 }, { c: 0x74, r: 0x59, l: 'Right', x: 15, y: 4, w: 1 },
  ];

  const KB_KEYS = [
    ...FALCHION_KEYS.filter(k => k.r > 0).map(k => [k.r, k.l]),
    [0x01, '` / ~'], [0x70, 'F1'], [0x71, 'F2'], [0x72, 'F3'], [0x73, 'F4'], [0x74, 'F5'],
    [0x75, 'F6'], [0x76, 'F7'], [0x77, 'F8'], [0x78, 'F9'], [0x79, 'F10'], [0x7a, 'F11'], [0x7b, 'F12'],
    [0x7c, 'Print Screen'], [0x7d, 'Scroll Lock'], [0x7e, 'Pause'],
    [0x50, 'Home'], [0x51, 'End'], [0x41, 'Menu'], [0x80, 'Right Win'],
  ];

  const KB_MEDIA = [
    [0xb7, 'Play / Pause'], [0xb6, 'Stop'], [0xb5, 'Next Track'], [0xb4, 'Previous Track'],
    [0xb8, 'Mute'], [0xbb, 'Volume Up'], [0xbc, 'Volume Down'],
  ];

  const KB_COMBO_PRESETS = [
    { name: 'Copy (Ctrl+C)', keys: [0x3a, 0x30] },
    { name: 'Paste (Ctrl+V)', keys: [0x3a, 0x31] },
    { name: 'Cut (Ctrl+X)', keys: [0x3a, 0x2f] },
    { name: 'Undo (Ctrl+Z)', keys: [0x3a, 0x2e] },
    { name: 'Select All (Ctrl+A)', keys: [0x3a, 0x1f] },
    { name: 'Switch App (Alt+Tab)', keys: [0x3c, 0x10] },
    { name: 'Show Desktop (Win+D)', keys: [0x3b, 0x21] },
    { name: 'Snipping Tool (Win+Shift+S)', keys: [0x3b, 0x2c, 0x20] },
    { name: 'Task Manager (Ctrl+Shift+Esc)', keys: [0x3a, 0x2c, 0x6e] },
  ];

  const KB_NATIVE_MODES = [
    { id: 0, name: 'Static', icon: '/asus/fx_static.svg' },
    { id: 1, name: 'Breathing', icon: '/asus/fx_breathing.svg' },
    { id: 2, name: 'Color Cycle', icon: '/asus/fx_colorcycle.svg' },
    { id: 3, name: 'Rainbow', icon: '/asus/fx_rainbow.svg' },
    { id: 4, name: 'Reactive', icon: '/asus/fx_reactive.svg' },
    { id: 5, name: 'Ripple', icon: '/asus/fx_ripple.svg' },
    { id: 6, name: 'Starry Night', icon: '/asus/fx_starrynight.svg' },
    { id: 7, name: 'Quicksand', icon: '/asus/fx_comet.svg' },
    { id: 8, name: 'Current', icon: '/asus/fx_flashanddash.svg' },
    { id: 9, name: 'Rain Drops', icon: '/asus/fx_ripple.svg' },
  ];

  const MOUSE_SLOTS = [
    { slot: 0, key: 'left', name: 'Left Click', view: 'top', col: 'left' },
    { slot: 6, key: 'up', name: 'Scroll Up', view: 'top', col: 'left' },
    { slot: 2, key: 'wheel', name: 'Wheel Click', view: 'top', col: 'left' },
    { slot: 7, key: 'down', name: 'Scroll Down', view: 'top', col: 'right' },
    { slot: 5, key: 'dpi', name: 'DPI Button', view: 'top', col: 'right' },
    { slot: 1, key: 'right', name: 'Right Click', view: 'top', col: 'right' },
    { slot: 3, key: 'back', name: 'Side Back', view: 'side', col: 'left' },
    { slot: 4, key: 'forward', name: 'Side Forward', view: 'side', col: 'right' },
  ];

  const MOUSE_CAT_ACTIONS = {
    mouse: [
      [0x1f0, 'Left Click'], [0x1f1, 'Right Click'], [0x1f2, 'Middle Click'],
      [0x1e4, 'Browser Back'], [0x1e5, 'Browser Forward'], [0x1e6, 'DPI Cycle'],
      [0x1e8, 'Scroll Up'], [0x1e9, 'Scroll Down'],
    ],
    key: [
      [0x0028, 'Enter'], [0x0029, 'Esc'], [0x002a, 'Backspace'], [0x002b, 'Tab'], [0x002c, 'Space'],
      [0x004c, 'Delete'], [0x0049, 'Insert'], [0x004a, 'Home'], [0x004d, 'End'], [0x004b, 'Page Up'], [0x004e, 'Page Down'],
      [0x0052, 'Up'], [0x0051, 'Down'], [0x0050, 'Left'], [0x004f, 'Right'],
      [0x00e0, 'Left Ctrl'], [0x00e1, 'Left Shift'], [0x00e2, 'Left Alt'], [0x00e3, 'Left Win'],
      [0x0004, 'A'], [0x0005, 'B'], [0x0006, 'C'], [0x0007, 'D'], [0x0008, 'E'], [0x0009, 'F'],
      [0x000a, 'G'], [0x000b, 'H'], [0x000c, 'I'], [0x000d, 'J'], [0x000e, 'K'], [0x000f, 'L'],
      [0x0010, 'M'], [0x0011, 'N'], [0x0012, 'O'], [0x0013, 'P'], [0x0014, 'Q'], [0x0015, 'R'],
      [0x0016, 'S'], [0x0017, 'T'], [0x0018, 'U'], [0x0019, 'V'], [0x001a, 'W'], [0x001b, 'X'],
      [0x001c, 'Y'], [0x001d, 'Z'],
      [0x001e, '1'], [0x001f, '2'], [0x0020, '3'], [0x0021, '4'], [0x0022, '5'],
      [0x0023, '6'], [0x0024, '7'], [0x0025, '8'], [0x0026, '9'], [0x0027, '0'],
      [0x003a, 'F1'], [0x003b, 'F2'], [0x003c, 'F3'], [0x003d, 'F4'], [0x003e, 'F5'], [0x003f, 'F6'],
      [0x0040, 'F7'], [0x0041, 'F8'], [0x0042, 'F9'], [0x0043, 'F10'], [0x0044, 'F11'], [0x0045, 'F12'],
      [0x0068, 'F13'], [0x0069, 'F14'], [0x006a, 'F15'], [0x006b, 'F16'], [0x006c, 'F17'], [0x006d, 'F18'],
      [0x006e, 'F19'], [0x006f, 'F20'], [0x0070, 'F21'], [0x0071, 'F22'], [0x0072, 'F23'], [0x0073, 'F24'],
    ],
    media: [
      [0x00cd, 'Play / Pause'], [0x00b5, 'Next Track'], [0x00b6, 'Previous Track'],
      [0x00b7, 'Stop'], [0x00e9, 'Volume Up'], [0x00ea, 'Volume Down'], [0x00e2, 'Mute'],
    ],
    disable: [
      [0x0000, 'Disabled'],
    ],
  };

  const MOUSE_NATIVE_MODES = [
    { id: 0, name: 'Static', icon: '/asus/fx_static.svg' },
    { id: 1, name: 'Breathing', icon: '/asus/fx_breathing.svg' },
    { id: 2, name: 'Color Cycle', icon: '/asus/fx_colorcycle.svg' },
    { id: 3, name: 'Rainbow', icon: '/asus/fx_rainbow.svg' },
    { id: 4, name: 'Reactive', icon: '/asus/fx_reactive.svg' },
    { id: 5, name: 'Comet', icon: '/asus/fx_comet.svg' },
    { id: 6, name: 'Battery Mode', icon: '/asus/fx_battery.svg' },
  ];

  /* Browser KeyboardEvent.code -> { kb: Falchion M602 code, hid: USB HID usage for Gladius } */
  const DOM_KEY_MAP = {
    Escape: { kb: 0x6e, hid: 0x29 }, Backquote: { kb: 0x01, hid: 0x35 },
    Digit1: { kb: 2, hid: 0x1e }, Digit2: { kb: 3, hid: 0x1f }, Digit3: { kb: 4, hid: 0x20 },
    Digit4: { kb: 5, hid: 0x21 }, Digit5: { kb: 6, hid: 0x22 }, Digit6: { kb: 7, hid: 0x23 },
    Digit7: { kb: 8, hid: 0x24 }, Digit8: { kb: 9, hid: 0x25 }, Digit9: { kb: 10, hid: 0x26 },
    Digit0: { kb: 11, hid: 0x27 }, Minus: { kb: 0x0c, hid: 0x2d }, Equal: { kb: 0x0d, hid: 0x2e },
    Backspace: { kb: 0x0f, hid: 0x2a }, Tab: { kb: 0x10, hid: 0x2b },
    KeyQ: { kb: 0x11, hid: 0x14 }, KeyW: { kb: 0x12, hid: 0x1a }, KeyE: { kb: 0x13, hid: 0x08 },
    KeyR: { kb: 0x14, hid: 0x15 }, KeyT: { kb: 0x15, hid: 0x17 }, KeyY: { kb: 0x16, hid: 0x1c },
    KeyU: { kb: 0x17, hid: 0x18 }, KeyI: { kb: 0x18, hid: 0x0c }, KeyO: { kb: 0x19, hid: 0x12 },
    KeyP: { kb: 0x1a, hid: 0x13 }, BracketLeft: { kb: 0x1b, hid: 0x2f }, BracketRight: { kb: 0x1c, hid: 0x30 },
    Backslash: { kb: 0x1d, hid: 0x31 }, CapsLock: { kb: 0x1e, hid: 0x39 },
    KeyA: { kb: 0x1f, hid: 0x04 }, KeyS: { kb: 0x20, hid: 0x16 }, KeyD: { kb: 0x21, hid: 0x07 },
    KeyF: { kb: 0x22, hid: 0x09 }, KeyG: { kb: 0x23, hid: 0x0a }, KeyH: { kb: 0x24, hid: 0x0b },
    KeyJ: { kb: 0x25, hid: 0x0d }, KeyK: { kb: 0x26, hid: 0x0e }, KeyL: { kb: 0x27, hid: 0x0f },
    Semicolon: { kb: 0x28, hid: 0x33 }, Quote: { kb: 0x29, hid: 0x34 }, Enter: { kb: 0x2b, hid: 0x28 },
    ShiftLeft: { kb: 0x2c, hid: 0xe1 }, KeyZ: { kb: 0x2e, hid: 0x1d }, KeyX: { kb: 0x2f, hid: 0x1b },
    KeyC: { kb: 0x30, hid: 0x06 }, KeyV: { kb: 0x31, hid: 0x19 }, KeyB: { kb: 0x32, hid: 0x05 },
    KeyN: { kb: 0x33, hid: 0x11 }, KeyM: { kb: 0x34, hid: 0x10 }, Comma: { kb: 0x35, hid: 0x36 },
    Period: { kb: 0x36, hid: 0x37 }, Slash: { kb: 0x37, hid: 0x38 }, ShiftRight: { kb: 0x39, hid: 0xe5 },
    ControlLeft: { kb: 0x3a, hid: 0xe0 }, MetaLeft: { kb: 0x3b, hid: 0xe3 }, AltLeft: { kb: 0x3c, hid: 0xe2 },
    Space: { kb: 0x3d, hid: 0x2c }, AltRight: { kb: 0x3e, hid: 0xe6 }, ControlRight: { kb: 0x40, hid: 0xe4 },
    ContextMenu: { kb: 0x41, hid: 0x65 }, Insert: { kb: 0x4b, hid: 0x49 }, Delete: { kb: 0x4c, hid: 0x4c },
    Home: { kb: 0x50, hid: 0x4a }, End: { kb: 0x51, hid: 0x4d }, PageUp: { kb: 0x55, hid: 0x4b },
    PageDown: { kb: 0x56, hid: 0x4e }, ArrowLeft: { kb: 0x4f, hid: 0x50 }, ArrowUp: { kb: 0x53, hid: 0x52 },
    ArrowDown: { kb: 0x54, hid: 0x51 }, ArrowRight: { kb: 0x59, hid: 0x4f },
    F1: { kb: 0x70, hid: 0x3a }, F2: { kb: 0x71, hid: 0x3b }, F3: { kb: 0x72, hid: 0x3c },
    F4: { kb: 0x73, hid: 0x3d }, F5: { kb: 0x74, hid: 0x3e }, F6: { kb: 0x75, hid: 0x3f },
    F7: { kb: 0x76, hid: 0x40 }, F8: { kb: 0x77, hid: 0x41 }, F9: { kb: 0x78, hid: 0x42 },
    F10: { kb: 0x79, hid: 0x43 }, F11: { kb: 0x7a, hid: 0x44 }, F12: { kb: 0x7b, hid: 0x45 },
    F13: { kb: 0, hid: 0x68 }, F14: { kb: 0, hid: 0x69 }, F15: { kb: 0, hid: 0x6a }, F16: { kb: 0, hid: 0x6b },
    F17: { kb: 0, hid: 0x6c }, F18: { kb: 0, hid: 0x6d }, F19: { kb: 0, hid: 0x6e }, F20: { kb: 0, hid: 0x6f },
    PrintScreen: { kb: 0x7c, hid: 0x46 }, ScrollLock: { kb: 0x7d, hid: 0x47 }, Pause: { kb: 0x7e, hid: 0x48 },
  };

  let state = null;
  let lastToastSeq = 0;
  let toastTimer = null;
  let appliedInitialArgs = false;

  const ui = {
    nav: 'lighting',
    selectedAura: 'all',
    auraTab: 'customize',
    kbSubtab: 'remap',
    kbCat: 'key',
    kbSource: 0x4b,
    kbTarget: 0x2b,
    kbComboKeys: [0x3a, 0x30],
    kbMacroId: '',
    kbPaintColor: [230, 0, 46],
    kbSelectedLed: 0x08,
    kbNative: { mode: 0, zone: 0, brightness: 100, colors: [[230, 0, 46], [0, 180, 255], [0, 0, 0]], dual: false, random: false, reverse: false, speed: 1 },
    mouseSubtab: 'buttons',
    mouseView: 'top',
    mouseSlot: 5,
    mouseCat: 'mouse',
    mouseDest: 0x1e6,
    mouseMacroId: '',
    mouseDpiStage: 1,
    mouseLiftConfirm: false,
    mouseNative: { mode: 0, zone: 3, brightness: 100, colors: [[230, 0, 46], [0, 0, 0], [0, 0, 0]], dual: false, random: false, reverse: false, speed: 1 },
    selectedFan: 'board:0',
    liveLow: 40,
    liveHigh: 80,
    wheelHsv: [350, 0.9, 0.9],
    draggingWheel: false,
    draggingCurve: false,
    draggingSeg: false,
    gdPaintColor: null,
    gdPaintDevId: '',
    lastStructKey: '',
    showDiag: false,
    /* Macro studio state */
    selectedMacroId: '',
    macroName: 'Quick Combo',
    macroSteps: [
      { key: 0x3a, press: true, delay_ms: 15 },
      { key: 0x30, press: true, delay_ms: 25 },
      { key: 0x30, press: false, delay_ms: 15 },
      { key: 0x3a, press: false, delay_ms: 0 },
    ],
    macroAddKey: 0x1f,
    macroAddDelay: 25,
    macroFixedDelay: false,
    macroBindKbKey: 0x4b,
    macroBindMouseSlot: 3,
    recording: false,
    recLastTs: 0,
    captureMode: null, /* null | 'kb-key' | 'kb-combo' | 'mouse-key' */
    /* Devices & Discovery state */
    devSubtab: 'connected', /* 'connected' | 'discover' */
    devFilter: 'all', /* 'all' | 'usb' | 'ble' | 'lan' | 'serial' */
    selectedDevMgr: '',
    selectedDiscIdx: -1,
    wirePresetId: '',
    wirePresetName: '',
    wire: {
      protocol: 'Wled',
      name: '',
      brand: 'WLED',
      kind: 'LightStrip',
      colour_order: 'Rgb',
      host: '',
      port: 4048,
      leds: 30,
      universe: 0,
      start_channel: 1,
      address: '',
      variant: 'ElkBledom',
      serial_port: 'COM3',
      baud: 115200,
      vid: '',
      pid: '',
      usage_page: '',
      interface: -1,
      report_id: 0,
      report_size: 64,
      packet_template: '00 {r} {g} {b}',
      use_feature_report: false,
    },
  };

  function ipc(type, payload = {}) {
    if (window.ipc && window.ipc.postMessage) {
      window.ipc.postMessage(JSON.stringify({ type, ...payload }));
    }
  }

  function pickAndUploadImage(devId) {
    const inp = document.createElement('input');
    inp.type = 'file';
    inp.accept = 'image/png,image/jpeg,image/webp,image/svg+xml';
    inp.onchange = () => {
      const file = inp.files && inp.files[0];
      if (!file) return;
      const reader = new FileReader();
      reader.onload = () => {
        if (typeof reader.result === 'string') {
          ipc('uploadDeviceImage', { id: devId, data_url: reader.result });
        }
      };
      reader.readAsDataURL(file);
    };
    inp.click();
  }

  function showToast(msg) {
    const el = document.getElementById('toast');
    if (!el || !msg) return;
    el.textContent = msg;
    el.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.remove('show'), 2600);
  }

  const esc = s => String(s ?? '').replace(/[&<>"']/g, m => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[m]));
  const plural = (n, s, p) => `${n} ${n === 1 ? s : (p || s + 's')}`;
  const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
  const rgbStr = c => `rgb(${c[0]},${c[1]},${c[2]})`;
  const hexStr = c => '#' + c.map(x => clamp(Math.round(x), 0, 255).toString(16).padStart(2, '0')).join('').toUpperCase();

  function parseHex(s) {
    const m = String(s).trim().replace(/^#/, '');
    if (/^[0-9a-fA-F]{6}$/.test(m)) {
      return [parseInt(m.slice(0, 2), 16), parseInt(m.slice(2, 4), 16), parseInt(m.slice(4, 6), 16)];
    }
    return null;
  }

  function rgbToHsv(r, g, b) {
    r /= 255; g /= 255; b /= 255;
    const max = Math.max(r, g, b), min = Math.min(r, g, b), d = max - min;
    let h = 0;
    if (d !== 0) {
      if (max === r) h = ((g - b) / d) % 6;
      else if (max === g) h = (b - r) / d + 2;
      else h = (r - g) / d + 4;
      h = Math.round(h * 60);
      if (h < 0) h += 360;
    }
    return [h, max === 0 ? 0 : d / max, max];
  }

  function hsvToRgb(h, s, v) {
    const c = v * s, x = c * (1 - Math.abs(((h / 60) % 2) - 1)), m = v - c;
    let r = 0, g = 0, b = 0;
    if (h < 60) [r, g, b] = [c, x, 0];
    else if (h < 120) [r, g, b] = [x, c, 0];
    else if (h < 180) [r, g, b] = [0, c, x];
    else if (h < 240) [r, g, b] = [0, x, c];
    else if (h < 300) [r, g, b] = [x, 0, c];
    else [r, g, b] = [c, 0, x];
    return [Math.round((r + m) * 255), Math.round((g + m) * 255), Math.round((b + m) * 255)];
  }

  function syncSliders(root = document) {
    root.querySelectorAll('input[type="range"]').forEach(sl => {
      const min = parseFloat(sl.min || '0');
      const max = parseFloat(sl.max || '100');
      const val = parseFloat(sl.value || '0');
      const pct = max > min ? ((val - min) / (max - min)) * 100 : 0;
      sl.style.setProperty('--pct', `${clamp(pct, 0, 100)}%`);
      if (!sl.dataset.pctBound) {
        sl.dataset.pctBound = '1';
        sl.addEventListener('input', () => {
          const v = parseFloat(sl.value || '0');
          const p = max > min ? ((v - min) / (max - min)) * 100 : 0;
          sl.style.setProperty('--pct', `${clamp(p, 0, 100)}%`);
        });
      }
    });
  }

  function kbKeyName(code) {
    const k = KB_KEYS.find(x => x[0] === code) || KB_MEDIA.find(x => x[0] === code);
    return k ? k[1] : `0x${Number(code).toString(16).toUpperCase()}`;
  }

  function mouseActionName(code, slot) {
    if (state && state.mouse_macro_binds && state.mouse_macro_binds[String(slot)]) {
      const mid = state.mouse_macro_binds[String(slot)];
      const m = (state.macros || []).find(x => x.id === mid);
      if (m) return `Macro: ${m.name}`;
    }
    for (const grp of Object.values(MOUSE_CAT_ACTIONS)) {
      const hit = grp.find(x => x[0] === code);
      if (hit) return hit[1];
    }
    return `0x${Number(code || 0).toString(16).toUpperCase().padStart(4, '0')}`;
  }

  function activeProfile() {
    if (!state || !state.profiles) return { brightness: 1, global: { effect: 'Static', color: [230, 25, 56], speed: 2 }, devices: {} };
    return state.profiles[state.active_profile] || Object.values(state.profiles)[0];
  }

  function deviceSettings(id) {
    const p = activeProfile();
    return (p.devices && p.devices[id]) || { synced: true, lighting: p.global, brightness: 1.0, rgb_headers: {}, colour_order: 'Rgb', leds: null };
  }

  function lightingForDevice(dev) {
    const p = activeProfile();
    const ds = deviceSettings(dev.id);
    if (!state.lights_enabled) return { effect: 'Off', color: [0, 0, 0], speed: 0 };
    return ds.synced ? p.global : ds.lighting;
  }

  function brandIconFor(dev) {
    const b = (dev.brand || '').toUpperCase();
    if (b === 'ASUS TUF') return '/asus/logo_tuf.png';
    if (b === 'ASUS ROG') return '/asus/logo_rog.png';
    if (b === 'ASUS') return '/asus/logo_asus.png';
    return null;
  }

  function renderBrandBadge(brand, corner = false) {
    if (!state || state.show_brands === false) return '';
    const b = (brand || '').trim();
    if (!b || b === 'Generic') return '';
    const u = b.toUpperCase();
    if (u === 'ASUS ROG') {
      return corner
        ? '<img class="dev-brand-corner" src="/asus/logo_rog.png" alt="ASUS ROG" />'
        : '<img class="ws-brand-logo" src="/asus/logo_rog.png" alt="ASUS ROG" style="height:15px;" />';
    }
    if (u === 'ASUS TUF') {
      return corner
        ? '<img class="dev-brand-corner" src="/asus/logo_tuf.png" alt="ASUS TUF" />'
        : '<img class="ws-brand-logo" src="/asus/logo_tuf.png" alt="ASUS TUF" style="height:15px;" />';
    }
    if (u === 'ASUS') {
      return corner
        ? '<img class="dev-brand-corner" src="/asus/logo_asus.png" alt="ASUS" />'
        : '<img class="ws-brand-logo" src="/asus/logo_asus.png" alt="ASUS" style="height:13px;" />';
    }
    const col = BRAND_COLORS[b] || 'var(--muted)';
    return `<span class="brand-chip ${corner ? 'corner' : ''}" style="--brand-col:${col};">${esc(b)}</span>`;
  }

  function kindIconSvg(kind) {
    switch (kind) {
      case 'Keyboard':
        return '<svg class="rail-svg" viewBox="0 0 24 24"><rect x="2" y="6" width="20" height="12" rx="2"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10"/></svg>';
      case 'Mouse':
        return '<svg class="rail-svg" viewBox="0 0 24 24"><rect x="6" y="3" width="12" height="18" rx="6"/><path d="M12 7v4"/></svg>';
      case 'Headset':
        return '<svg class="rail-svg" viewBox="0 0 24 24"><path d="M4 13a8 8 0 0 1 16 0"/><rect x="3" y="13" width="4" height="7" rx="2"/><rect x="17" y="13" width="4" height="7" rx="2"/></svg>';
      case 'Motherboard':
        return '<svg class="rail-svg" viewBox="0 0 24 24"><rect x="4" y="4" width="16" height="16" rx="2"/><rect x="9" y="9" width="6" height="6" rx="1"/></svg>';
      case 'Ram':
        return '<svg class="rail-svg" viewBox="0 0 24 24"><rect x="3" y="8" width="18" height="8" rx="1.5"/><path d="M7 16v3M12 16v3M17 16v3"/></svg>';
      case 'Gpu':
        return '<svg class="rail-svg" viewBox="0 0 24 24"><rect x="2" y="6" width="20" height="12" rx="2"/><circle cx="9" cy="12" r="2.8"/><circle cx="16" cy="12" r="2.8"/></svg>';
      case 'Fan':
        return '<svg class="rail-svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="2.2"/><path d="M12 9.8C12 6 14.8 3.5 17 4.8c2 1.2 1 4.5-2.8 5.2M14.2 12c3.8 0 6.3 2.8 5 5-1.2 2-4.5 1-5.2-2.8M12 14.2c0 3.8-2.8 6.3-5 5-2-1.2-1-4.5 2.8-5.2M9.8 12C6 12 3.5 9.2 4.8 7c1.2-2 4.5-1 5.2 2.8"/></svg>';
      case 'LightStrip':
        return '<svg class="rail-svg" viewBox="0 0 24 24"><rect x="3" y="9" width="18" height="6" rx="3"/><circle cx="7" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="17" cy="12" r="1"/></svg>';
      default:
        return '<svg class="rail-svg" viewBox="0 0 24 24"><rect x="4" y="5" width="16" height="14" rx="2"/><path d="M8 12h8"/></svg>';
    }
  }

  /* ---------- Global Key Capture (Live Macro Recorder + Live Key/Combo Capture) ---------- */
  window.addEventListener('keydown', e => {
    const mapped = DOM_KEY_MAP[e.code];
    if (ui.recording) {
      if (e.repeat) return;
      e.preventDefault();
      if (!mapped || !mapped.kb) return;
      if (ui.macroSteps.length >= 60) {
        ui.recording = false;
        showToast('Reached 60-step hardware macro limit');
        render();
        return;
      }
      const now = performance.now();
      const delta = ui.recLastTs ? Math.round(clamp(now - ui.recLastTs, 5, 2000)) : 0;
      if (ui.macroSteps.length > 0 && !ui.macroFixedDelay) {
        ui.macroSteps[ui.macroSteps.length - 1].delay_ms = delta;
      }
      ui.recLastTs = now;
      ui.macroSteps.push({ key: mapped.kb, press: true, delay_ms: ui.macroFixedDelay ? ui.macroAddDelay : 15 });
      render();
      return;
    }
    if (ui.captureMode) {
      e.preventDefault();
      if (e.code === 'Escape' && ui.captureMode === 'kb-combo' && ui.kbComboKeys.length === 0) {
        ui.captureMode = null;
        render();
        return;
      }
      if (!mapped) return;
      if (ui.captureMode === 'kb-key' && mapped.kb) {
        ui.kbTarget = mapped.kb;
        ui.captureMode = null;
        render();
      } else if (ui.captureMode === 'mouse-key' && mapped.hid) {
        ui.mouseDest = mapped.hid;
        ui.captureMode = null;
        render();
      } else if (ui.captureMode === 'kb-combo' && mapped.kb) {
        const chord = [];
        if (e.ctrlKey && mapped.kb !== 0x3a && mapped.kb !== 0x40) chord.push(0x3a);
        if (e.shiftKey && mapped.kb !== 0x2c && mapped.kb !== 0x39) chord.push(0x2c);
        if (e.altKey && mapped.kb !== 0x3c && mapped.kb !== 0x3e) chord.push(0x3c);
        if (e.metaKey && mapped.kb !== 0x3b && mapped.kb !== 0x80) chord.push(0x3b);
        chord.push(mapped.kb);
        ui.kbComboKeys = chord.slice(0, 4);
        if (!['ControlLeft', 'ControlRight', 'ShiftLeft', 'ShiftRight', 'AltLeft', 'AltRight', 'MetaLeft', 'MetaRight'].includes(e.code)) {
          ui.captureMode = null;
        }
        render();
      }
      return;
    }
    /* Live physical key-press illumination on the photorealistic Falchion Ace deck */
    const tag = e.target && e.target.tagName;
    if (tag !== 'INPUT' && tag !== 'SELECT' && tag !== 'TEXTAREA' && mapped && mapped.kb && ui.kbSubtab === 'remap') {
      const hit = document.querySelector(`.kb-hit[data-kremap="${mapped.kb}"]`);
      if (hit) hit.classList.add('live-press');
    }
  });

  window.addEventListener('keyup', e => {
    const mapped = DOM_KEY_MAP[e.code];
    if (!ui.recording) {
      if (mapped && mapped.kb) {
        const hit = document.querySelector(`.kb-hit[data-kremap="${mapped.kb}"]`);
        if (hit) hit.classList.remove('live-press');
      }
      return;
    }
    e.preventDefault();
    if (!mapped || !mapped.kb || ui.macroSteps.length >= 60) return;
    const now = performance.now();
    const delta = ui.recLastTs ? Math.round(clamp(now - ui.recLastTs, 5, 2000)) : 0;
    if (ui.macroSteps.length > 0 && !ui.macroFixedDelay) {
      ui.macroSteps[ui.macroSteps.length - 1].delay_ms = delta;
    }
    ui.recLastTs = now;
    ui.macroSteps.push({ key: mapped.kb, press: false, delay_ms: 0 });
    render();
  });

  /* ---------- Host State Updates ---------- */
  window.__rgbitExportBundle = function (jsonText) {
    try {
      const blob = new Blob([String(jsonText || '')], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = 'rgbit-devices.json';
      document.body.appendChild(a);
      a.click();
      a.remove();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
    } catch (_) {
      showToast('Export failed');
    }
  };

  window.__rgbitUpdate = function (next) {
    state = next;
    if (state) {
      if (state.live_low != null) ui.liveLow = state.live_low;
      if (state.live_high != null) ui.liveHigh = state.live_high;
    }
    if (!appliedInitialArgs && state) {
      appliedInitialArgs = true;
      const navArg = state.initial_nav;
      if (navArg === 'cooling' || navArg === 'settings' || navArg === 'lighting' || navArg === 'macros' || navArg === 'devices') {
        ui.nav = navArg;
      } else if (navArg && navArg.startsWith('device:')) {
        ui.nav = navArg;
      } else if (navArg === 'aura') {
        ui.nav = 'lighting';
      } else if (navArg === 'keyboard') {
        const kb = (state.devices || []).find(d => d.kind === 'Keyboard');
        if (kb) ui.nav = 'device:' + kb.id;
      } else if (navArg === 'mouse') {
        const m = (state.devices || []).find(d => d.kind === 'Mouse');
        if (m) ui.nav = 'device:' + m.id;
      } else if (navArg === 'headset') {
        const h = (state.devices || []).find(d => d.kind === 'Headset');
        if (h) ui.nav = 'device:' + h.id;
      }
      if (state.initial_subtab) {
        if (['customize', 'presets', 'live'].includes(state.initial_subtab)) ui.auraTab = state.initial_subtab;
        if (['remap', 'perkey', 'lighting', 'hotkeys'].includes(state.initial_subtab)) ui.kbSubtab = state.initial_subtab;
        if (['buttons', 'performance', 'lighting', 'power'].includes(state.initial_subtab)) ui.mouseSubtab = state.initial_subtab;
        if (['connected', 'discover'].includes(state.initial_subtab)) ui.devSubtab = state.initial_subtab;
      }
      if (state.initial_view === 'side' || state.initial_view === 'top') {
        ui.mouseView = state.initial_view;
        ui.mouseSlot = state.initial_view === 'side' ? 3 : 5;
        ui.mouseDest = state.initial_view === 'side' ? 0x1e4 : 0x1e6;
      }
      if (state.macros && state.macros.length > 0) {
        ui.selectedMacroId = state.macros[0].id;
        ui.macroName = state.macros[0].name;
        ui.macroSteps = state.macros[0].steps.map(s => ({ ...s }));
        ui.kbMacroId = state.macros[0].id;
        ui.mouseMacroId = state.macros[0].id;
      }
    }
    if (state.toast_seq && state.toast_seq !== lastToastSeq) {
      lastToastSeq = state.toast_seq;
      showToast(state.toast);
    }
    render(false);
  };

  function computeStructKey() {
    if (!state) return '';
    const f = state.fans || {};
    const snaps = {};
    for (const [k, v] of Object.entries(state.snapshots || {})) {
      if (!v) continue;
      const { battery, charging, ...rest } = v;
      snaps[k] = rest;
    }
    return JSON.stringify({
      ui: [ui.nav, ui.selectedAura, ui.auraTab, ui.kbSubtab, ui.kbCat, ui.kbSource, ui.kbTarget, ui.kbComboKeys, ui.kbMacroId, ui.kbSelectedLed, ui.kbPaintColor, ui.kbNative, ui.mouseSubtab, ui.mouseView, ui.mouseSlot, ui.mouseCat, ui.mouseDest, ui.mouseMacroId, ui.mouseDpiStage, ui.mouseLiftConfirm, ui.mouseNative, ui.selectedFan, ui.showDiag, ui.selectedMacroId, ui.macroName, ui.macroSteps.length, ui.recording, ui.captureMode, ui.devSubtab, ui.devFilter, ui.selectedDevMgr, ui.selectedDiscIdx, ui.wirePresetId, ui.wire.protocol, ui.wire.universe, ui.wire.start_channel],
      dark: state.dark_mode, sb: state.show_brands, spv: state.show_peripheral_visuals, rm: state.reduce_motion, ap: state.active_profile, le: state.lights_enabled,
      la: state.live_active, lm: state.live_mode, lts: state.live_temp_source, ll: state.live_low, lh: state.live_high, wp: (state.wiring_presets || []).length,
      n: state.notice, st: state.started, sc: state.scanning,
      prof: state.profiles, devs: state.devices,
      devMeta: (state.devices || []).map(d => {
        const ds = deviceSettings(d.id);
        return [d.id, d.image || '', d.visual || '', d.brand || '', !!d.hidden, ds.leds ? ds.leds.map(c => c.join(',')).join(';') : ''];
      }),
      disc: (state.discovery && state.discovery.items) || [], macs: (state.macros || []).map(m => [m.id, m.name, m.steps.length]),
      kbl: state.keyboard_key_labels, mmb: state.mouse_macro_binds, kbg: state.keyboard_gains, kbb: state.keyboard_brightness, wt: state.white_test,
      lapp: state.launch_apps, lact: state.launcher_active,
      auto: state.autostart, min: state.start_minimized,
      fmeta: {
        oh: f.overheat, goh: f.gpu_overheat, bw: f.board_writable, errs: f.errors,
        bf: (f.board_fans || []).map(b => [b.index, b.name, b.min_duty, b.mode, b.rpm > 0]),
        gf: (f.gpu_fans || []).map(g => [g.cooler_id, g.min_level, g.mode]),
        tc: (f.temps || []).slice(0, 3).map(t => t.name), hasGpu: f.gpu_temp != null,
      },
      snaps,
      logLen: ui.showDiag ? (state.log || []).length : 0,
    });
  }

  function patchLiveTelemetry() {
    if (!state) return;
    const fans = state.fans || {};
    const cpuT = fans.cpu_temp != null ? `${fans.cpu_temp}°C` : '—';
    const gpuT = fans.gpu_temp != null ? `${fans.gpu_temp}°C` : '—';
    const rtCpu = document.getElementById('rt-cpu');
    const rtGpu = document.getElementById('rt-gpu');
    if (rtCpu) rtCpu.textContent = cpuT;
    if (rtGpu) rtGpu.textContent = gpuT;
    const liveCpu = document.getElementById('live-cpu-temp');
    if (liveCpu) liveCpu.textContent = (state.live_temp_source || 'cpu').toLowerCase() === 'gpu' ? gpuT : cpuT;

    /* Update sidebar peripheral battery badges without rebuilding nav */
    (state.devices || []).forEach(d => {
      if (!['Keyboard', 'Mouse', 'Headset'].includes(d.kind)) return;
      const badge = document.querySelector(`.rail-btn[data-nav="device:${CSS.escape(d.id)}"] .rail-badge`);
      if (badge) {
        const snap = state.snapshots && state.snapshots[d.id];
        badge.textContent = snap && snap.battery != null ? `${snap.battery}%` : '';
      }
    });

    /* Patch Cooling live sensors, fan RPMs, spin duration & live curve dot in place */
    if (ui.nav === 'cooling') {
      const cards = [
        ...(fans.temps || []).slice(0, 3).map(t => ({ label: t.name, val: t.c })),
        ...(fans.gpu_temp != null ? [{ label: fans.gpu_name || 'GPU', val: fans.gpu_temp }] : []),
      ];
      cards.forEach((c, idx) => {
        const tile = document.querySelector(`.sensor-tile[data-sensor-idx="${idx}"]`);
        if (!tile) return;
        const col = c.val >= 80 ? 'var(--bad)' : c.val >= 65 ? 'var(--warn)' : 'var(--ok)';
        const vEl = tile.querySelector('.sensor-val');
        const fEl = tile.querySelector('.sensor-fill');
        if (vEl) { vEl.textContent = `${c.val}°C`; vEl.style.color = col; }
        if (fEl) { fEl.style.width = `${clamp(c.val, 0, 100)}%`; fEl.style.background = col; }
      });

      const allFans = [
        ...(fans.board_fans || []).filter(b => b.rpm > 0 || b.index === 0).map(b => ({
          key: `board:${b.index}`, rpm: b.rpm, level: null, min: b.min_duty, mode: b.mode, sensorTemp: fans.cpu_temp, sensorName: 'CPU',
        })),
        ...(fans.gpu_fans || []).map(g => ({
          key: `gpu:${g.cooler_id}`, rpm: g.rpm, level: g.level, min: Math.max(30, g.min_level || 30), mode: g.mode, sensorTemp: fans.gpu_temp, sensorName: 'GPU',
        })),
      ];
      allFans.forEach(item => {
        const row = document.querySelector(`.fan-row[data-sfan="${CSS.escape(item.key)}"]`);
        if (!row) return;
        const rpmEl = row.querySelector('.fan-rpm-val');
        if (rpmEl) rpmEl.textContent = `${item.rpm} RPM`;
        const blade = row.querySelector('.fan-blade');
        if (blade) {
          const dur = item.rpm > 0 ? Math.max(0.45, Math.min(3.5, 2800 / item.rpm)).toFixed(2) + 's' : '0s';
          blade.style.setProperty('--fan-dur', dur);
          blade.style.animation = item.rpm === 0 ? 'none' : '';
        }
        const subEl = row.querySelector('.fan-sub-val');
        if (subEl) {
          const mLbl = item.mode.kind === 'fixed' ? `Fixed ${item.mode.fixed}%` : item.mode.kind === 'curve' ? 'Smart Curve' : 'BIOS Auto';
          subEl.textContent = `${item.level != null ? `${item.level}% · ` : ''}${mLbl}`;
        }
      });

      const sel = allFans.find(x => x.key === ui.selectedFan);
      if (sel) {
        const headMeta = document.getElementById('curve-head-meta');
        if (headMeta) {
          headMeta.textContent = `${sel.rpm} RPM · Floor ${sel.min}% · ${sel.sensorName} ${sel.sensorTemp != null ? sel.sensorTemp + '°C' : '—'}`;
        }
        const liveGrp = document.getElementById('curve-live-group');
        if (liveGrp && sel.mode.kind === 'curve' && sel.sensorTemp != null && !ui.draggingCurve) {
          const padL = 44, padR = 18, padT = 18, padB = 30, pw = 600 - padL - padR, ph = 250 - padT - padB;
          const toX = t => padL + ((t - 20) / 80) * pw;
          const toY = d => padT + ph - (d / 100) * ph;
          const sorted = [...sel.mode.points].map(p => [p[0], Math.max(sel.min, p[1])]).sort((a, b) => a[0] - b[0]);
          const lx = toX(clamp(sel.sensorTemp, 20, 100));
          let ld = sorted[sorted.length - 1][1];
          if (sel.sensorTemp <= sorted[0][0]) ld = sorted[0][1];
          else {
            for (let i = 0; i < sorted.length - 1; i++) {
              const [t0, d0] = sorted[i], [t1, d1] = sorted[i + 1];
              if (sel.sensorTemp <= t1) { ld = t1 > t0 ? Math.round(d0 + (d1 - d0) * ((sel.sensorTemp - t0) / (t1 - t0))) : d1; break; }
            }
          }
          const ly = toY(ld);
          liveGrp.innerHTML = `<line x1="${lx}" y1="${padT}" x2="${lx}" y2="${padT + ph}" stroke="var(--ok)" stroke-dasharray="3 3" stroke-width="1.2"/><circle cx="${lx}" cy="${ly}" r="5" fill="var(--ok)" stroke="#fff" stroke-width="1.5"/>`;
        }
      }
    }

    /* Patch Battery Rings in place (Headset or Mouse Power) */
    if (ui.nav.startsWith('device:')) {
      const id = ui.nav.slice(7);
      const snap = state.snapshots && state.snapshots[id];
      const arc = document.getElementById('bat-ring-arc');
      const pctEl = document.getElementById('bat-ring-pct');
      const stEl = document.getElementById('bat-ring-state');
      if (arc && pctEl) {
        const hasBat = snap && snap.battery != null;
        const pct = hasBat ? snap.battery : 0;
        const circ = 2 * Math.PI * 42;
        arc.setAttribute('stroke-dashoffset', String(circ * (1 - pct / 100)));
        pctEl.textContent = hasBat ? `${pct}%` : '—';
        if (stEl) stEl.textContent = snap && snap.charging ? 'Charging' : 'Battery';
      }
      const gdBat = document.getElementById('gd-bat-tag');
      if (gdBat) gdBat.textContent = snap && snap.battery != null ? `${snap.battery}%` : '—';
    }
  }

  /* 60fps in-place hardware lighting preview (zero innerHTML teardown during drags or hovers) */
  function previewHardwareLighting({ targetId, color, effect, brightness }) {
    const ALL_FX = ['fx-static', 'fx-breathing', 'fx-spectrum', 'fx-wave', 'fx-starry', 'fx-comet', 'fx-flashdash', 'fx-strobe', 'fx-fade', 'fx-off'];
    const prof = activeProfile();
    const bri = brightness != null ? clamp(brightness, 0, 1) : clamp(prof.brightness ?? 1, 0, 1);

    const applyToUnit = (bay, eff, col, devBri) => {
      const isOff = !state.lights_enabled || eff === 'Off' || devBri <= 0;
      const fxCls = isOff ? 'fx-off' : fxClassFor(eff);
      const isSpec = eff === 'Wave' || eff === 'Spectrum' || eff === 'Fade';
      const baseLvl = isOff ? 0 : (isSpec ? 1 : Math.min(1, Math.max(col[0], col[1], col[2]) / 255));
      const lvl = (baseLvl * devBri).toFixed(2);
      const cStr = rgbStr(isOff ? [0, 0, 0] : col);
      bay.querySelectorAll('.hw-led, .hw-led-bloom, .hw-svg-glow, .hw-minimal-fill, .hw-photo-accent').forEach(el => {
        el.style.setProperty('--led-col', cStr);
        el.style.setProperty('--led-lvl', lvl);
        el.classList.remove(...ALL_FX);
        el.classList.add(fxCls);
      });
    };

    document.querySelectorAll('.dev-bay[data-sel-dev]').forEach(bay => {
      const id = bay.dataset.selDev;
      const ds = deviceSettings(id);
      const match = targetId === 'all' ? ds.synced : (id === targetId);
      if (!match) return;
      const curL = ds.synced ? prof.global : ds.lighting;
      const nextEff = effect || curL.effect || 'Static';
      const nextCol = color || curL.color || [230, 0, 46];
      const devBri = targetId === 'all' ? bri * clamp(ds.brightness ?? 1, 0, 1) : bri;
      applyToUnit(bay, nextEff, nextCol, devBri);
    });

    /* Also mirror live color/effect onto the sidebar telemetry bar */
    const rtBar = document.querySelector('#rail-telemetry .rt-bar');
    if (rtBar && (targetId === 'all' || !targetId)) {
      const eff = effect || (prof.global && prof.global.effect) || 'Static';
      const col = color || (prof.global && prof.global.color) || [230, 0, 46];
      const isOff = !state.lights_enabled || eff === 'Off' || bri <= 0;
      const isSpec = !isOff && (eff === 'Wave' || eff === 'Spectrum' || eff === 'Fade');
      const isAnimBar = !isOff && ['Wave', 'Spectrum', 'Fade', 'Comet', 'FlashDash', 'Breathing'].includes(eff);
      rtBar.style.background = isOff ? 'var(--seam-hi)' : isSpec
        ? 'linear-gradient(90deg,#ff1e56,#ff9a00,#00e676,#00b8ff,#9b51e0,#ff1e56)'
        : isAnimBar
          ? `linear-gradient(90deg, transparent, ${rgbStr(col)}, transparent)`
          : rgbStr(col);
      rtBar.classList.toggle('anim', isAnimBar);
    }
  }

  /* ---------- Top-Level Shell Render ---------- */
  function render(forceFull = true) {
    if (!state) return;
    document.documentElement.setAttribute('data-theme', state.dark_mode ? 'dark' : 'light');
    document.documentElement.classList.toggle('reduce-motion', !!state.reduce_motion);

    const nextStructKey = computeStructKey();
    if (!forceFull && (ui.draggingWheel || ui.draggingCurve || ui.draggingSeg || ui.lastStructKey === nextStructKey)) {
      patchLiveTelemetry();
      return;
    }
    ui.lastStructKey = nextStructKey;

    const viewKey = [ui.nav, ui.auraTab, ui.kbSubtab, ui.mouseSubtab, ui.mouseView].join('|');
    const shouldAnimate = ui.lastViewKey !== viewKey;
    ui.lastViewKey = viewKey;

    /* Profile selector in rail */
    const pSel = document.getElementById('profile-select');
    const pNames = Object.keys(state.profiles || {});
    if (pSel) {
      const cur = pSel.dataset.keys || '';
      if (cur !== pNames.join('|')) {
        pSel.innerHTML = pNames.map(n => `<option value="${esc(n)}">${esc(n)}</option>`).join('');
        pSel.dataset.keys = pNames.join('|');
      }
      pSel.value = state.active_profile;
    }

    /* Device & Macro badges */
    const dCount = (state.devices || []).length;
    const dcEl = document.getElementById('nav-dev-count');
    if (dcEl) dcEl.textContent = dCount > 0 ? String(dCount) : '';
    const mCount = (state.macros || []).length;
    const mcEl = document.getElementById('nav-macro-count');
    if (mcEl) mcEl.textContent = mCount > 0 ? String(mCount) : '';

    /* Rail status dot */
    const dot = document.getElementById('status-dot');
    const hasErr = (state.devices || []).some(d => d.last_error);
    if (dot) {
      dot.className = 'status-dot' + (hasErr ? ' err' : '');
      dot.title = state.started ? `${(state.devices || []).length} devices connected` : 'Detecting hardware';
    }

    /* Rail lights toggle + theme icon */
    const lBtn = document.getElementById('btn-lights-rail');
    if (lBtn) {
      lBtn.textContent = state.lights_enabled ? 'Lights off' : 'Lights on';
      lBtn.classList.toggle('off', !state.lights_enabled);
    }
    const tBtn = document.getElementById('btn-theme-toggle');
    if (tBtn) {
      tBtn.innerHTML = state.dark_mode
        ? '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M4.93 4.93l1.41 1.41m11.32 11.32 1.41 1.41M2 12h2m16 0h2M4.93 19.07l1.41-1.41m11.32-11.32 1.41-1.41"/></svg>'
        : '<svg viewBox="0 0 24 24"><path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/></svg>';
      tBtn.title = state.dark_mode ? 'Switch to light theme' : 'Switch to dark theme';
    }

    /* Rail live telemetry dock */
    const rt = document.getElementById('rail-telemetry');
    if (rt) {
      const prof = activeProfile();
      const gl = prof.global || { effect: 'Static', color: [230, 0, 46] };
      const isOff = !state.lights_enabled || gl.effect === 'Off';
      const isSpec = !isOff && (gl.effect === 'Wave' || gl.effect === 'Spectrum' || gl.effect === 'Fade');
      const isAnimBar = !isOff && ['Wave', 'Spectrum', 'Fade', 'Comet', 'FlashDash', 'Breathing'].includes(gl.effect);
      const barBg = isOff ? 'var(--seam-hi)' : isSpec
        ? 'linear-gradient(90deg,#ff1e56,#ff9a00,#00e676,#00b8ff,#9b51e0,#ff1e56)'
        : isAnimBar
          ? `linear-gradient(90deg, transparent, ${rgbStr(gl.color || [230, 0, 46])}, transparent)`
          : rgbStr(gl.color || [230, 0, 46]);
      const fans = state.fans || {};
      const cpuT = fans.cpu_temp != null ? `${fans.cpu_temp}°C` : '—';
      const gpuT = fans.gpu_temp != null ? `${fans.gpu_temp}°C` : '—';
      const briPct = Math.round((prof.brightness ?? 1) * 100);
      rt.innerHTML = `
        <div class="rt-bar ${isAnimBar ? 'anim' : ''}" style="background:${barBg};"></div>
        <div class="rt-row">
          <span class="rt-k">${isOff ? 'Lights Off' : esc(state.live_active ? state.live_mode : gl.effect)}</span>
          <span id="rt-bri" class="rt-v">${isOff ? '0%' : briPct + '%'}</span>
        </div>
        <div class="rt-temps">
          <div class="rt-temp-cell"><span class="rt-k">CPU</span><span id="rt-cpu" class="rt-v">${cpuT}</span></div>
          <div class="rt-temp-cell"><span class="rt-k">GPU</span><span id="rt-gpu" class="rt-v">${gpuT}</span></div>
        </div>`;
    }

    /* Rail devices */
    const devNav = document.getElementById('nav-devices');
    const periphs = (state.devices || []).filter(d => !d.hidden && (
      ['Keyboard', 'Mouse', 'Headset', 'Controller', 'Accessory'].includes(d.kind)
      || (d.capabilities && d.capabilities.custom_wired)
    ));
    devNav.innerHTML = periphs.map(d => {
      const active = ui.nav === 'device:' + d.id;
      const isTuf = (d.brand || '').toUpperCase() === 'ASUS TUF';
      const snap = state.snapshots && state.snapshots[d.id];
      const bat = snap && snap.battery != null ? `${snap.battery}%` : '';
      const shortName = d.name.replace(' Wireless', '');
      const bIcon = state.show_brands !== false ? brandIconFor(d) : null;
      const icoHtml = bIcon ? `<img class="rail-logo" src="${bIcon}" alt="" />` : kindIconSvg(d.kind);
      return `<button class="rail-btn ${isTuf ? 'tuf' : ''} ${active ? 'active' : ''}" data-nav="device:${esc(d.id)}" type="button">
        ${icoHtml}
        <span>${esc(shortName)}</span>
        <span class="rail-badge">${esc(bat)}</span>
      </button>`;
    }).join('');

    document.querySelectorAll('.rail-btn[data-nav]').forEach(btn => {
      btn.classList.toggle('active', btn.dataset.nav === ui.nav);
      btn.onclick = () => {
        ui.recording = false;
        ui.captureMode = null;
        ui.nav = btn.dataset.nav;
        render();
      };
    });

    /* Physically glide the sidebar active indicator blade */
    const railInd = document.getElementById('rail-indicator');
    const railScroll = document.getElementById('rail-scroll');
    if (railInd && railScroll) {
      const actBtn = railScroll.querySelector('.rail-btn.active');
      if (actBtn) {
        railInd.style.transform = `translateY(${actBtn.offsetTop}px)`;
        railInd.style.height = `${actBtn.offsetHeight}px`;
        railInd.classList.add('visible');
        railInd.classList.toggle('tuf', actBtn.classList.contains('tuf'));
      } else {
        railInd.classList.remove('visible');
      }
    }

    const ws = document.getElementById('workspace');
    if (ui.nav === 'lighting') renderLighting(ws);
    else if (ui.nav === 'devices') renderDevices(ws);
    else if (ui.nav === 'cooling') renderCooling(ws);
    else if (ui.nav === 'macros') renderMacros(ws);
    else if (ui.nav === 'settings') renderSettings(ws);
    else if (ui.nav.startsWith('device:')) {
      const id = ui.nav.slice(7);
      const dev = (state.devices || []).find(d => d.id === id);
      if (!dev) { ui.nav = 'lighting'; renderLighting(ws); }
      else if (dev.model_key === 'falchion_ace' && dev.capabilities && dev.capabilities.key_remap) renderFalchion(ws, dev);
      else if (dev.model_key === 'gladius3' && dev.capabilities && dev.capabilities.mouse_buttons) renderGladius(ws, dev);
      else if (dev.model_key === 'tuf_h3' && dev.capabilities && dev.capabilities.battery) renderHeadset(ws, dev);
      else renderGenericDevice(ws, dev);
    }
    if (shouldAnimate && !state.reduce_motion) {
      const mainPane = ws.querySelector('.canvas-pane, .studio-col, .preview-hero, .cooling-wrap, .macro-shell, .h3-showcase, .settings-grid');
      if (mainPane) mainPane.classList.add('view-enter');
      const insp = ws.querySelector('.inspector-pane');
      if (insp) insp.classList.add('insp-enter');
      ws.querySelectorAll('.dev-bay').forEach((el, idx) => {
        el.style.setProperty('--stagger', String(idx));
        el.classList.add('bay-enter');
      });
    }
    syncSliders(ws);
  }

  /* ---------- View 1: Lighting ---------- */
  function renderLighting(ws) {
    const prof = activeProfile();
    const lightDevs = (state.devices || []).filter(d => !d.hidden && d.led_count > 0);
    const ramDevs = lightDevs.filter(d => d.kind === 'Ram');
    const otherDevs = lightDevs.filter(d => d.kind !== 'Ram');
    const mbDev = lightDevs.find(d => d.kind === 'Motherboard' && d.rgb_headers && d.rgb_headers.length > 0);
    const cards = [...otherDevs];
    if (ramDevs.length > 0) {
      const ramLabel = ramDevs.length === 1 ? ramDevs[0].name : `Memory (${ramDevs.length}× DIMM)`;
      cards.push({
        id: ramDevs[0].id,
        ramGroup: ramDevs,
        name: ramLabel,
        brand: ramDevs[0].brand,
        model_key: ramDevs[0].model_key,
        visual: ramDevs[0].visual,
        transport: ramDevs[0].transport,
        kind: 'Ram',
        led_count: ramDevs.reduce((a, b) => a + b.led_count, 0),
      });
    }

    let targetName = 'All Synced Devices';
    let targetLighting = prof.global;
    let targetDev = null;
    if (ui.selectedAura !== 'all') {
      if (ui.selectedAura.startsWith('header:') && mbDev) {
        const parts = ui.selectedAura.split(':');
        const num = parts[2];
        const ds = deviceSettings(mbDev.id);
        const hs = ds.rgb_headers && ds.rgb_headers[num];
        targetName = (hs && hs.name) || `12V RGB Header ${num}`;
        targetLighting = (hs && !hs.synced) ? hs.lighting : prof.global;
      } else {
        targetDev = lightDevs.find(d => d.id === ui.selectedAura) || null;
        if (targetDev) {
          targetName = targetDev.kind === 'Ram'
            ? (ramDevs.length === 1 ? ramDevs[0].name : `Memory (${ramDevs.length}× DIMM)`)
            : targetDev.name;
          const ds = deviceSettings(targetDev.id);
          targetLighting = ds.synced ? prof.global : ds.lighting;
        } else {
          ui.selectedAura = 'all';
        }
      }
    }

    const curColor = targetLighting.color || [230, 0, 46];
    if (!ui.draggingWheel) ui.wheelHsv = rgbToHsv(curColor[0], curColor[1], curColor[2]);
    const fxMeta = EFFECTS.find(f => f.id === targetLighting.effect) || EFFECTS[0];
    const syncedCount = lightDevs.filter(d => deviceSettings(d.id).synced).length;
    const globalPct = clamp(Math.round((prof.brightness ?? 1) * 100), 0, 100);

    ws.innerHTML = `
      <header class="ws-header">
        <div class="ws-title-group">
          <img class="ws-brand-logo" src="/asus/fx_aurasync.svg" alt="" style="filter:var(--ico-filter);height:16px;" />
          <h1 class="ws-title">Lighting</h1>
          <span class="ws-meta">${syncedCount} of ${lightDevs.length} synced</span>
        </div>
        <div class="ws-actions">
          <span class="sec-label" style="margin:0;">Brightness</span>
          <input id="global-bright" type="range" min="0" max="100" step="5" value="${globalPct}" style="width:110px;" aria-label="Global brightness" />
          <span id="global-bright-val" class="mono" style="font-size:11.5px;min-width:34px;text-align:right;">${globalPct}%</span>
          <button id="btn-all-sync" class="btn sm ${ui.selectedAura === 'all' ? '' : 'ghost'}" type="button">All Devices</button>
          <button id="btn-reapply" class="btn sm ghost" type="button">Re-apply</button>
        </div>
      </header>

      <div class="split-body">
        <div class="canvas-pane">
          ${state.notice ? `<div class="alert warn"><span>${esc(state.notice)}</span></div>` : ''}
          <div class="dev-grid">
            ${cards.map(dev => {
              const ds = deviceSettings(dev.id);
              const l = lightingForDevice(dev);
              const isOff = !state.lights_enabled || l.effect === 'Off';
              const col = isOff ? [0, 0, 0] : (l.color || [230, 0, 46]);
              const isAnimSpectrum = l.effect === 'Wave' || l.effect === 'Spectrum' || l.effect === 'Fade';
              const devBri = clamp((prof.brightness ?? 1) * (ds.brightness ?? 1), 0, 1);
              const ledLvl = isOff ? 0 : (isAnimSpectrum ? 1 : Math.min(1, Math.max(col[0], col[1], col[2]) / 255)) * devBri;
              const isSel = ui.selectedAura === dev.id;
              const fxCls = isOff ? 'fx-off' : fxClassFor(l.effect);
              const compact = state.show_peripheral_visuals === false || dev.visual === 'minimal';
              return `
                <div class="dev-bay ${isSel ? 'selected' : ''} ${compact ? 'compact-bay' : ''}" data-sel-dev="${esc(dev.id)}">
                  <div class="dev-stage">
                    ${renderBrandBadge(dev.brand, true)}
                    ${renderDeviceVisual(dev, col, fxCls, ledLvl)}
                  </div>
                  <div class="dev-foot">
                    <div style="min-width:0;">
                      <div class="dev-name">${esc(dev.name)}</div>
                      <div class="dev-sub">${plural(dev.led_count, 'LED')} · ${esc(state.live_active ? state.live_mode : l.effect)}</div>
                    </div>
                    <button class="sync-pill ${ds.synced ? 'on' : ''}" data-toggle-sync="${esc(dev.id)}" type="button">${ds.synced ? 'Synced' : 'Custom'}</button>
                  </div>
                </div>`;
            }).join('')}
          </div>

          ${mbDev ? renderBoardHeaders(mbDev, prof) : ''}
        </div>

        <aside class="inspector-pane" aria-label="Lighting controls">
          <div class="row-between">
            <div style="min-width:0;">
              <div class="sec-label" style="margin-bottom:2px;">Target</div>
              <div class="obj-title" style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${esc(targetName)}</div>
            </div>
            ${ui.selectedAura === 'all' ? '<span class="tag">Synced</span>' : '<button class="btn sm" id="insp-back-all" type="button">All</button>'}
          </div>

          ${targetDev ? renderDeviceTrim(targetDev) : ''}

          <div class="insp-tabs" role="tablist" aria-label="Lighting inspector mode">
            ${[['customize', 'Customize'], ['presets', 'Presets'], ['live', 'Live Sync']].map(([id, lbl]) => `
              <button class="insp-tab ${ui.auraTab === id ? 'active' : ''}" data-aura-tab="${id}" type="button">${lbl}</button>
            `).join('')}
          </div>

          ${ui.auraTab === 'presets' ? `
            <div>
              <div class="sec-label">Scenes</div>
              <div class="preset-cards">
                ${AURA_PRESETS.map((pr, idx) => `
                  <button class="preset-card" data-preset="${idx}" type="button">
                    <div class="preset-banner" style="background:${pr.grad};"></div>
                    <div class="preset-card-head">
                      <img class="preset-ico" src="${pr.icon}" alt="" />
                      <span class="preset-name">${esc(pr.name)}</span>
                    </div>
                    <div class="preset-meta">${esc(pr.meta)}</div>
                  </button>`).join('')}
              </div>
            </div>
          ` : ''}

          ${ui.auraTab === 'customize' ? `
            <div>
              <div class="sec-label">Effect</div>
              <div class="fx-grid">
                ${EFFECTS.map(fx => `
                  <button class="fx-btn ${!state.live_active && targetLighting.effect === fx.id ? 'active' : ''}" data-fx="${fx.id}" type="button">
                    <img src="${fx.icon}" alt="" />
                    <span>${esc(fx.name)}</span>
                  </button>`).join('')}
              </div>
            </div>

            ${fxMeta.hasColor && !state.live_active ? `
              <div class="divider"></div>
              <div class="picker-wrap">
                <div class="sec-label" style="margin:0;">Color</div>
                <canvas id="sv-field" class="sv-canvas" width="560" height="260"></canvas>
                <canvas id="hue-bar" class="hue-canvas" width="560" height="24"></canvas>
                <div class="color-readout">
                  <div class="readout-top">
                    <div id="color-chip" class="color-chip" style="background:${rgbStr(curColor)};"></div>
                    <label class="readout-cell"><span>HEX</span><input id="rgb-hex" value="${hexStr(curColor)}" aria-label="Hex color" /></label>
                  </div>
                  <div class="readout-rgb">
                    <label class="readout-cell"><span>R</span><input id="rgb-r" type="number" min="0" max="255" value="${curColor[0]}" /></label>
                    <label class="readout-cell"><span>G</span><input id="rgb-g" type="number" min="0" max="255" value="${curColor[1]}" /></label>
                    <label class="readout-cell"><span>B</span><input id="rgb-b" type="number" min="0" max="255" value="${curColor[2]}" /></label>
                  </div>
                </div>
                <div class="swatch-bars">
                  ${SWATCHES.map(sw => {
                    const act = sw[0] === curColor[0] && sw[1] === curColor[1] && sw[2] === curColor[2];
                    return `<button class="swatch-bar ${act ? 'active' : ''}" data-sw="${sw.join(',')}" style="background:${rgbStr(sw)};" type="button" aria-label="Color ${hexStr(sw)}"></button>`;
                  }).join('')}
                </div>
              </div>` : ''}

            ${fxMeta.hasSpeed && !state.live_active ? `
              <div class="divider"></div>
              <div>
                <div class="row-between" style="margin-bottom:4px;">
                  <span class="sec-label" style="margin:0;">Effect Speed</span>
                  <span class="mono muted" style="font-size:11.5px;">${['Slowest', 'Slow', 'Medium', 'Fast', 'Fastest'][targetLighting.speed ?? 2]}</span>
                </div>
                <input id="fx-speed" type="range" min="0" max="4" step="1" value="${targetLighting.speed ?? 2}" aria-label="Effect speed" />
              </div>` : ''}
          ` : ''}

          ${ui.auraTab === 'live' ? (() => {
            const liveSrc = (state.live_temp_source || 'cpu').toLowerCase();
            const liveLow = state.live_low ?? 40;
            const liveHigh = state.live_high ?? 80;
            const curTemp = liveSrc === 'gpu'
              ? (state.fans && state.fans.gpu_temp != null ? `${state.fans.gpu_temp}°C` : '—')
              : (state.fans && state.fans.cpu_temp != null ? `${state.fans.cpu_temp}°C` : '—');
            return `
            <div class="col" style="gap:10px;">
              <div class="row-between">
                <span class="sec-label" style="margin:0;">Reactive Engine</span>
                ${state.live_active ? '<span class="tag ok">Active</span>' : '<span class="tag">Idle</span>'}
              </div>
              <div class="live-stack">
                ${[
                  ['AudioPulse', 'Audio Pulse', '/asus/fx_music.svg',
                    `<span class="live-viz pulse">${[9, 14, 7, 13, 10].map((h, i) => `<span class="live-viz-bar" style="--vh:${h}px;--vd:${(0.55 + i * 0.11).toFixed(2)}s;--vdel:${(i * 0.08).toFixed(2)}s;"></span>`).join('')}</span>`],
                  ['AudioColor', 'Audio Spectrum', '/asus/fx_music.svg',
                    `<span class="live-viz spec">${[['#ff1e56', 11], ['#ff9a00', 14], ['#facc15', 9], ['#00e676', 13], ['#00b8ff', 12], ['#6366f1', 8], ['#c026d3', 13]].map(([c, h], i) => `<span class="live-viz-bar" style="background:${c};--vh:${h}px;--vd:${(0.48 + (i % 3) * 0.14).toFixed(2)}s;--vdel:${(i * 0.06).toFixed(2)}s;"></span>`).join('')}</span>`],
                  ['Screen', 'Screen Ambient', '/asus/fx_aurasync.svg',
                    `<span class="live-viz-ribbon"></span>`],
                  ['Temperature', 'Thermal', '/asus/fx_battery.svg',
                    `<span class="live-viz-therm"><span id="live-cpu-temp">${curTemp}</span><span class="live-viz-therm-bar"></span></span>`],
                ].map(([id, name, ico, viz]) => `
                  <button class="preset-card ${state.live_active && state.live_mode === id ? 'active' : ''}" data-live="${id}" type="button">
                    <div class="preset-card-head">
                      <img class="preset-ico" src="${ico}" alt="" />
                      <span class="preset-name">${esc(name)}</span>
                      ${viz}
                    </div>
                  </button>`).join('')}
              </div>
              <div class="live-temp-row">
                <div class="row-between">
                  <span class="sec-label" style="margin:0;">Sensor</span>
                  <div class="seg" role="group" aria-label="Thermal sensor">
                    <button class="seg-btn ${liveSrc !== 'gpu' ? 'active' : ''}" data-live-src="cpu" type="button">CPU</button>
                    <button class="seg-btn ${liveSrc === 'gpu' ? 'active' : ''}" data-live-src="gpu" type="button">GPU</button>
                  </div>
                </div>
                <div class="wire-grid-2">
                  <div class="wire-field">
                    <label>Low °C</label>
                    <input id="live-low" class="input sm full mono" type="number" min="20" max="95" value="${Math.round(liveLow)}" />
                  </div>
                  <div class="wire-field">
                    <label>High °C</label>
                    <input id="live-high" class="input sm full mono" type="number" min="25" max="105" value="${Math.round(liveHigh)}" />
                  </div>
                </div>
              </div>
              ${state.live_active ? '<button class="btn danger" id="live-stop" type="button">Stop Sync</button>' : ''}
            </div>`;
          })() : ''}
        </aside>
      </div>
    `;

    /* Wire header actions */
    const gb = document.getElementById('global-bright');
    if (gb) {
      gb.oninput = () => {
        document.getElementById('global-bright-val').textContent = `${gb.value}%`;
        const rtBri = document.getElementById('rt-bri');
        if (rtBri && state.lights_enabled) rtBri.textContent = `${gb.value}%`;
        previewHardwareLighting({ targetId: 'all', brightness: parseInt(gb.value, 10) / 100 });
      };
      gb.onchange = () => ipc('setGlobalBrightness', { value: parseInt(gb.value, 10) / 100 });
    }
    document.getElementById('btn-all-sync').onclick = () => { ui.selectedAura = 'all'; render(); };
    document.getElementById('btn-reapply').onclick = () => ipc('reapply');
    const backAll = document.getElementById('insp-back-all');
    if (backAll) backAll.onclick = () => { ui.selectedAura = 'all'; render(); };

    /* Device card clicks & sync toggles */
    ws.querySelectorAll('[data-sel-dev]').forEach(el => {
      el.onclick = e => {
        if (e.target.closest('[data-toggle-sync]')) return;
        ui.selectedAura = el.dataset.selDev;
        render();
      };
    });
    ws.querySelectorAll('[data-toggle-sync]').forEach(btn => {
      btn.onclick = e => {
        e.stopPropagation();
        const id = btn.dataset.toggleSync;
        const card = cards.find(c => c.id === id);
        const next = !deviceSettings(id).synced;
        if (card && card.ramGroup) card.ramGroup.forEach(r => ipc('setDeviceSynced', { id: r.id, synced: next }));
        else ipc('setDeviceSynced', { id, synced: next });
      };
    });

    /* Header tiles */
    ws.querySelectorAll('[data-hdr-sel]').forEach(el => {
      el.onclick = e => {
        if (e.target.closest('button') || e.target.closest('input')) return;
        ui.selectedAura = el.dataset.hdrSel;
        render();
      };
    });
    ws.querySelectorAll('[data-hdr-sync]').forEach(btn => {
      btn.onclick = e => {
        e.stopPropagation();
        const [devId, num] = btn.dataset.hdrSync.split(':');
        const ds = deviceSettings(devId);
        const cur = ds.rgb_headers && ds.rgb_headers[num] ? ds.rgb_headers[num].synced : true;
        ipc('setHeaderSynced', { id: devId, number: parseInt(num, 10), synced: !cur });
      };
    });
    ws.querySelectorAll('[data-hdr-name]').forEach(inp => {
      inp.onchange = () => {
        const [devId, num] = inp.dataset.hdrName.split(':');
        ipc('setHeaderName', { id: devId, number: parseInt(num, 10), name: inp.value.trim() });
      };
    });

    /* Device trim & channel order */
    const devBr = document.getElementById('dev-bright');
    if (devBr && targetDev) {
      devBr.oninput = () => {
        document.getElementById('dev-bright-val').textContent = `${devBr.value}%`;
        previewHardwareLighting({ targetId: targetDev.id, brightness: clamp(prof.brightness ?? 1, 0, 1) * (parseInt(devBr.value, 10) / 100) });
      };
      devBr.onchange = () => {
        const val = parseInt(devBr.value, 10) / 100;
        if (targetDev.kind === 'Ram') ramDevs.forEach(r => ipc('setDeviceBrightness', { id: r.id, value: val }));
        else ipc('setDeviceBrightness', { id: targetDev.id, value: val });
      };
    }
    const devOrd = document.getElementById('dev-order');
    if (devOrd && targetDev) {
      devOrd.onchange = () => ipc('setDeviceColourOrder', { id: targetDev.id, order: devOrd.value });
    }

    function sendLighting(effect, color, speed) {
      if (state.live_active) ipc('liveStop');
      const payload = { target: ui.selectedAura, effect, r: color[0], g: color[1], b: color[2], speed };
      if (targetDev && targetDev.kind === 'Ram') {
        ramDevs.forEach(r => ipc('setLighting', { ...payload, target: r.id }));
      } else {
        ipc('setLighting', payload);
      }
    }

    ws.querySelectorAll('[data-aura-tab]').forEach(btn => {
      btn.onclick = () => { ui.auraTab = btn.dataset.auraTab; render(); };
    });

    ws.querySelectorAll('[data-preset]').forEach(btn => {
      const pr = AURA_PRESETS[parseInt(btn.dataset.preset, 10)];
      if (pr) {
        btn.onmouseenter = () => previewHardwareLighting({ targetId: ui.selectedAura, effect: pr.effect, color: pr.color });
        btn.onmouseleave = () => previewHardwareLighting({ targetId: ui.selectedAura, effect: targetLighting.effect, color: curColor });
      }
      btn.onclick = () => {
        if (pr) sendLighting(pr.effect, pr.color, pr.speed);
      };
    });
    ws.querySelectorAll('[data-fx]').forEach(btn => {
      btn.onclick = () => sendLighting(btn.dataset.fx, curColor, targetLighting.speed ?? 2);
    });
    ws.querySelectorAll('[data-sw]').forEach(btn => {
      btn.onclick = () => {
        const c = btn.dataset.sw.split(',').map(Number);
        sendLighting(targetLighting.effect === 'Off' ? 'Static' : targetLighting.effect, c, targetLighting.speed ?? 2);
      };
    });

    const rr = document.getElementById('rgb-r'), rg = document.getElementById('rgb-g'), rb = document.getElementById('rgb-b'), rh = document.getElementById('rgb-hex');
    if (rr && rg && rb) {
      const applyRgb = () => {
        const c = [clamp(parseInt(rr.value, 10) || 0, 0, 255), clamp(parseInt(rg.value, 10) || 0, 0, 255), clamp(parseInt(rb.value, 10) || 0, 0, 255)];
        sendLighting(targetLighting.effect === 'Off' ? 'Static' : targetLighting.effect, c, targetLighting.speed ?? 2);
      };
      rr.onchange = rg.onchange = rb.onchange = applyRgb;
    }
    if (rh) {
      rh.onchange = () => {
        const c = parseHex(rh.value);
        if (c) sendLighting(targetLighting.effect === 'Off' ? 'Static' : targetLighting.effect, c, targetLighting.speed ?? 2);
      };
    }
    const sp = document.getElementById('fx-speed');
    if (sp) sp.onchange = () => sendLighting(targetLighting.effect, curColor, parseInt(sp.value, 10));

    ws.querySelectorAll('[data-live]').forEach(btn => {
      btn.onclick = () => ipc('liveStart', {
        mode: btn.dataset.live,
        r: curColor[0], g: curColor[1], b: curColor[2],
        low: ui.liveLow, high: ui.liveHigh,
        source: state.live_temp_source || 'cpu',
      });
    });
    const emitTempSettings = (srcOverride) => {
      const lowEl = document.getElementById('live-low');
      const highEl = document.getElementById('live-high');
      const nextLow = lowEl ? clamp(parseInt(lowEl.value, 10) || 40, 20, 95) : ui.liveLow;
      const nextHigh = highEl ? clamp(parseInt(highEl.value, 10) || 80, 25, 105) : ui.liveHigh;
      ui.liveLow = nextLow;
      ui.liveHigh = nextHigh;
      ipc('setLiveTempSettings', {
        source: srcOverride || state.live_temp_source || 'cpu',
        low: nextLow,
        high: nextHigh,
      });
    };
    ws.querySelectorAll('[data-live-src]').forEach(btn => {
      btn.onclick = () => emitTempSettings(btn.dataset.liveSrc);
    });
    const lowInp = document.getElementById('live-low');
    const highInp = document.getElementById('live-high');
    if (lowInp) lowInp.onchange = () => emitTempSettings();
    if (highInp) highInp.onchange = () => emitTempSettings();
    const liveStop = document.getElementById('live-stop');
    if (liveStop) liveStop.onclick = () => ipc('liveStop');

    const sv = document.getElementById('sv-field');
    const hb = document.getElementById('hue-bar');
    if (sv && hb) setupProColorPicker(
      sv,
      hb,
      c => sendLighting(targetLighting.effect === 'Off' ? 'Static' : targetLighting.effect, c, targetLighting.speed ?? 2),
      c => previewHardwareLighting({ targetId: ui.selectedAura, effect: targetLighting.effect === 'Off' ? 'Static' : targetLighting.effect, color: c }),
    );
  }

  function fxClassFor(eff) {
    if (eff === 'Breathing') return 'fx-breathing';
    if (eff === 'Spectrum') return 'fx-spectrum';
    if (eff === 'Wave') return 'fx-wave';
    if (eff === 'StarryNight') return 'fx-starry';
    if (eff === 'Comet') return 'fx-comet';
    if (eff === 'FlashDash') return 'fx-flashdash';
    if (eff === 'Strobe') return 'fx-strobe';
    if (eff === 'Fade') return 'fx-fade';
    if (eff === 'Off') return 'fx-off';
    return 'fx-static';
  }

  function renderVectorHardware(kindKey, col, fxCls, ledLvl) {
    const c = rgbStr(col);
    const lvl = (ledLvl ?? 1).toFixed(2);
    const k = String(kindKey || 'accessory').toLowerCase();
    const st = `--led-col:${c};--led-lvl:${lvl};`;
    let inner = '';
    if (k === 'keyboard') {
      inner = `
        <rect class="hw-svg-body" x="14" y="34" width="212" height="72" rx="7"/>
        <rect class="hw-svg-glow ${fxCls}" style="${st}" x="20" y="96" width="200" height="4" rx="2"/>
        ${[0,1,2,3].map(r => [0,1,2,3,4,5,6,7,8,9,10,11].map(i => `<rect class="hw-svg-glow ${fxCls}" style="${st}" x="${24 + i * 16}" y="${43 + r * 12}" width="12" height="8" rx="1.5"/>`).join('')).join('')}`;
    } else if (k === 'mouse') {
      inner = `
        <rect class="hw-svg-body" x="88" y="14" width="64" height="104" rx="30"/>
        <line class="hw-svg-line" x1="120" y1="14" x2="120" y2="54"/>
        <rect class="hw-svg-glow ${fxCls}" style="${st}" x="116" y="28" width="8" height="20" rx="4"/>
        <circle class="hw-svg-glow ${fxCls}" style="${st}" cx="120" cy="84" r="9"/>
        <path class="hw-svg-glow ${fxCls}" style="${st}" d="M92 98 Q120 122 148 98 L145 103 Q120 126 95 103 Z"/>`;
    } else if (k === 'headset') {
      inner = `
        <path class="hw-svg-line" d="M62 66 A58 54 0 0 1 178 66" stroke-width="6"/>
        <rect class="hw-svg-body" x="48" y="58" width="26" height="48" rx="11"/>
        <rect class="hw-svg-body" x="166" y="58" width="26" height="48" rx="11"/>
        <rect class="hw-svg-glow ${fxCls}" style="${st}" x="53" y="68" width="6" height="28" rx="3"/>
        <rect class="hw-svg-glow ${fxCls}" style="${st}" x="181" y="68" width="6" height="28" rx="3"/>`;
    } else if (k === 'gpu') {
      inner = `
        <rect class="hw-svg-body" x="18" y="34" width="204" height="68" rx="6"/>
        <circle class="hw-svg-detail" cx="68" cy="68" r="22"/>
        <circle class="hw-svg-detail" cx="120" cy="68" r="22"/>
        <circle class="hw-svg-detail" cx="172" cy="68" r="22"/>
        <rect class="hw-svg-glow ${fxCls}" style="${st}" x="24" y="39" width="192" height="4" rx="2"/>
        <rect class="hw-svg-glow ${fxCls}" style="${st}" x="24" y="93" width="192" height="4" rx="2"/>`;
    } else if (k === 'motherboard') {
      inner = `
        <rect class="hw-svg-body" x="62" y="12" width="116" height="108" rx="6"/>
        <rect class="hw-svg-detail" x="94" y="34" width="38" height="38" rx="4"/>
        <rect class="hw-svg-detail" x="142" y="26" width="22" height="54" rx="2"/>
        <rect class="hw-svg-glow ${fxCls}" style="${st}" x="68" y="20" width="10" height="44" rx="3"/>
        <rect class="hw-svg-glow ${fxCls}" style="${st}" x="132" y="88" width="36" height="22" rx="3"/>
        <rect class="hw-svg-glow ${fxCls}" style="${st}" x="74" y="106" width="44" height="4" rx="2"/>`;
    } else if (k === 'ram') {
      inner = [0,1,2,3].map(i => `
        <rect class="hw-svg-body" x="${66 + i * 30}" y="18" width="20" height="96" rx="3"/>
        <rect class="hw-svg-glow ${fxCls}" style="${st}" x="${69 + i * 30}" y="22" width="14" height="20" rx="2"/>
        <rect class="hw-svg-glow ${fxCls}" style="${st}" x="${69 + i * 30}" y="46" width="14" height="58" rx="2"/>`).join('');
    } else if (k === 'fan') {
      inner = `
        <rect class="hw-svg-body" x="66" y="12" width="108" height="108" rx="14"/>
        <circle class="hw-svg-detail" cx="120" cy="66" r="42"/>
        <circle class="hw-svg-glow ${fxCls}" style="${st}" cx="120" cy="66" r="40" fill-opacity="0.22"/>
        <circle class="hw-svg-glow ${fxCls}" style="${st}" cx="120" cy="66" r="14"/>`;
    } else if (k === 'lightstrip' || k === 'strip') {
      inner = `
        <rect class="hw-svg-body" x="14" y="54" width="212" height="24" rx="12"/>
        <rect class="hw-svg-glow ${fxCls}" style="${st}" x="22" y="61" width="196" height="10" rx="5"/>`;
    } else {
      inner = `
        <rect class="hw-svg-body" x="52" y="28" width="136" height="76" rx="10"/>
        <rect class="hw-svg-detail" x="66" y="42" width="108" height="36" rx="4"/>
        <rect class="hw-svg-glow ${fxCls}" style="${st}" x="66" y="88" width="108" height="6" rx="3"/>`;
    }
    return `<div class="hw-svg-unit"><svg class="hw-svg-frame" viewBox="0 0 240 132">${inner}</svg></div>`;
  }

  function renderDeviceVisual(dev, col, fxCls, ledLvl) {
    const c = rgbStr(col);
    const lvl = (ledLvl ?? 1).toFixed(2);
    if (state && (state.show_peripheral_visuals === false || dev.visual === 'minimal')) {
      return `
        <div class="hw-minimal">
          <div class="hw-minimal-bar">
            <div class="hw-minimal-fill ${fxCls}" style="--led-col:${c};--led-lvl:${lvl};"></div>
          </div>
          <div class="hw-minimal-meta">
            <span>${esc(dev.transport || dev.kind)}</span>
            <span>·</span>
            <span>${plural(dev.led_count || 0, 'LED')}</span>
          </div>
        </div>`;
    }
    if (dev.image) {
      return `
        <div class="hw-unit custom-photo">
          <img class="hw-base" src="/user-img/${encodeURIComponent(dev.image)}" alt="${esc(dev.name)}" />
          <div class="hw-photo-accent ${fxCls}" style="--led-col:${c};--led-lvl:${lvl};"></div>
        </div>`;
    }
    const layer = (baseUrl, maskUrl, cls, alt) => `
      <div class="hw-unit ${cls}">
        <img class="hw-base" src="${baseUrl}" alt="${esc(alt)}" />
        <div class="hw-led-bloom ${fxCls}" style="--led-col:${c};--led-lvl:${lvl};-webkit-mask-image:url('${maskUrl}');mask-image:url('${maskUrl}');"></div>
        <div class="hw-led ${fxCls}" style="--led-col:${c};--led-lvl:${lvl};-webkit-mask-image:url('${maskUrl}');mask-image:url('${maskUrl}');"></div>
      </div>`;
    if (!dev.visual || dev.visual === 'auto') {
      if (dev.model_key === 'falchion_ace') return layer('/asus/falchion_base.png', '/asus/falchion_leds_mask.png', 'kb-wide', dev.name);
      if (dev.model_key === 'gladius3') return layer('/asus/gladius_base.png', '/asus/gladius_leds_mask.png', 'tall-cutout', dev.name);
      if (dev.model_key === 'rtx3060') return layer('/asus/rtx3060_card.png', '/asus/rtx3060_leds_mask.png', '', dev.name);
      if (dev.model_key === 'b450f') return layer('/asus/b450f_base.png', '/asus/b450f_leds_mask.png', 'tall-cutout', dev.name);
      if (dev.model_key === 'tridentz') return layer('/asus/tridentz_card.png', '/asus/tridentz_leds_mask.png', 'tall-cutout diffuser-blend', dev.name);
      if (dev.model_key === 'tuf_h3') return `<div class="hw-unit tall-cutout"><img class="hw-base" src="/asus/tuf_h3_card.png" alt="${esc(dev.name)}" /></div>`;
    }
    return renderVectorHardware(dev.visual && dev.visual !== 'auto' ? dev.visual : dev.kind, col, fxCls, ledLvl);
  }

  function renderBoardHeaders(mbDev, prof) {
    const ds = deviceSettings(mbDev.id);
    return `
      <div class="headers-section">
        <div class="sec-label">Motherboard 12V RGB Headers</div>
        <div class="headers-strip">
          ${mbDev.rgb_headers.map(h => {
            const hs = (ds.rgb_headers && ds.rgb_headers[String(h.number)]) || { name: '', synced: true, lighting: prof.global };
            const key = `header:${mbDev.id}:${h.number}`;
            return `
              <div class="header-tile ${ui.selectedAura === key ? 'selected' : ''}" data-hdr-sel="${esc(key)}">
                <img class="header-pin-img" src="/asus/rgb_header.svg" alt="" />
                <div class="col" style="flex:1;min-width:0;gap:5px;">
                  <div class="row-between">
                    <input class="input" style="height:26px;flex:1;min-width:0;" data-hdr-name="${esc(mbDev.id)}:${h.number}" value="${esc(hs.name || `RGB Header ${h.number}`)}" />
                    <button class="sync-pill ${hs.synced ? 'on' : ''}" data-hdr-sync="${esc(mbDev.id)}:${h.number}" type="button">${hs.synced ? 'Synced' : 'Custom'}</button>
                  </div>
                  <div class="dev-sub">${esc(hs.synced ? prof.global.effect : hs.lighting.effect)} · 4-pin 12V</div>
                </div>
              </div>`;
          }).join('')}
        </div>
      </div>`;
  }

  function renderDeviceTrim(dev) {
    const ds = deviceSettings(dev.id);
    const pct = Math.round((ds.brightness ?? 1) * 100);
    return `
      <div class="col" style="gap:6px;">
        <div class="row-between">
          <span class="muted" style="font-size:11.5px;">Device brightness</span>
          <span id="dev-bright-val" class="mono" style="font-size:11.5px;">${pct}%</span>
        </div>
        <input id="dev-bright" type="range" min="0" max="100" step="5" value="${pct}" aria-label="Device brightness" />
        ${dev.colour_order ? `
          <div class="row-between" style="margin-top:4px;">
            <span class="muted" style="font-size:11.5px;">Channel order</span>
            <select id="dev-order" class="select" style="height:26px;">
              ${['Rgb', 'Rbg', 'Grb', 'Gbr', 'Brg', 'Bgr'].map(o => `<option value="${o}" ${ds.colour_order === o ? 'selected' : ''}>${o.toUpperCase()}</option>`).join('')}
            </select>
          </div>` : ''}
      </div>`;
  }

  /* ---------- Pro 2D Saturation/Brightness + Hue Bar Color Picker ---------- */
  function setupProColorPicker(svCanvas, hueCanvas, onCommit, onPreview) {
    const sCtx = svCanvas.getContext('2d');
    const hCtx = hueCanvas.getContext('2d');
    const SW = svCanvas.width, SH = svCanvas.height;
    const HW = hueCanvas.width, HH = hueCanvas.height;

    function draw() {
      const [h, s, v] = ui.wheelHsv;
      // 2D S/V field
      sCtx.clearRect(0, 0, SW, SH);
      const gx = sCtx.createLinearGradient(0, 0, SW, 0);
      gx.addColorStop(0, '#ffffff');
      gx.addColorStop(1, `hsl(${h},100%,50%)`);
      sCtx.fillStyle = gx;
      sCtx.fillRect(0, 0, SW, SH);

      const gy = sCtx.createLinearGradient(0, 0, 0, SH);
      gy.addColorStop(0, 'rgba(0,0,0,0)');
      gy.addColorStop(1, '#000000');
      sCtx.fillStyle = gy;
      sCtx.fillRect(0, 0, SW, SH);

      const px = clamp(s * SW, 15, SW - 15);
      const py = clamp((1 - v) * SH, 15, SH - 15);
      const rgb = hsvToRgb(h, s, v);
      sCtx.beginPath();
      sCtx.arc(px, py, 11, 0, Math.PI * 2);
      sCtx.fillStyle = rgbStr(rgb);
      sCtx.fill();
      sCtx.lineWidth = 3.5;
      sCtx.strokeStyle = '#ffffff';
      sCtx.stroke();
      sCtx.beginPath();
      sCtx.arc(px, py, 13, 0, Math.PI * 2);
      sCtx.lineWidth = 1.5;
      sCtx.strokeStyle = 'rgba(0,0,0,0.65)';
      sCtx.stroke();

      // Horizontal 360deg Hue bar
      hCtx.clearRect(0, 0, HW, HH);
      const hg = hCtx.createLinearGradient(0, 0, HW, 0);
      hg.addColorStop(0, '#ff0000');
      hg.addColorStop(1 / 6, '#ffff00');
      hg.addColorStop(2 / 6, '#00ff00');
      hg.addColorStop(3 / 6, '#00ffff');
      hg.addColorStop(4 / 6, '#0000ff');
      hg.addColorStop(5 / 6, '#ff00ff');
      hg.addColorStop(1, '#ff0000');
      hCtx.fillStyle = hg;
      hCtx.fillRect(0, 0, HW, HH);

      const hx = clamp((h / 360) * HW, 5, HW - 5);
      hCtx.fillStyle = '#ffffff';
      hCtx.fillRect(hx - 4, 0, 8, HH);
      hCtx.strokeStyle = 'rgba(0,0,0,0.75)';
      hCtx.lineWidth = 2;
      hCtx.strokeRect(hx - 4, 1, 8, HH - 2);
    }

    function syncReadouts(commit) {
      draw();
      const rgb = hsvToRgb(ui.wheelHsv[0], ui.wheelHsv[1], ui.wheelHsv[2]);
      const chip = document.getElementById('color-chip');
      if (chip) chip.style.background = rgbStr(rgb);
      const rr = document.getElementById('rgb-r'), rg = document.getElementById('rgb-g'), rb = document.getElementById('rgb-b'), rh = document.getElementById('rgb-hex');
      if (rr && rg && rb) { rr.value = rgb[0]; rg.value = rgb[1]; rb.value = rgb[2]; }
      if (rh) rh.value = hexStr(rgb);
      if (onPreview) onPreview(rgb);
      if (commit) onCommit(rgb);
    }

    function pickSv(e, commit) {
      const rect = svCanvas.getBoundingClientRect();
      ui.wheelHsv[1] = clamp((e.clientX - rect.left) / rect.width, 0, 1);
      ui.wheelHsv[2] = clamp(1 - (e.clientY - rect.top) / rect.height, 0, 1);
      syncReadouts(commit);
    }

    function pickHue(e, commit) {
      const rect = hueCanvas.getBoundingClientRect();
      ui.wheelHsv[0] = clamp(((e.clientX - rect.left) / rect.width) * 360, 0, 359.9);
      syncReadouts(commit);
    }

    svCanvas.onpointerdown = e => { svCanvas.setPointerCapture(e.pointerId); ui.draggingWheel = true; pickSv(e, true); };
    svCanvas.onpointermove = e => { if (ui.draggingWheel) pickSv(e, false); };
    svCanvas.onpointerup = e => { if (!ui.draggingWheel) return; pickSv(e, true); ui.draggingWheel = false; };

    hueCanvas.onpointerdown = e => { hueCanvas.setPointerCapture(e.pointerId); ui.draggingWheel = true; pickHue(e, true); };
    hueCanvas.onpointermove = e => { if (ui.draggingWheel) pickHue(e, false); };
    hueCanvas.onpointerup = e => { if (!ui.draggingWheel) return; pickHue(e, true); ui.draggingWheel = false; };

    draw();
  }

  /* ---------- View 2: Unified Macros Studio (Falchion Ace + Gladius III) ---------- */
  /* ---------- Reusable Pro 2D Spectrum + Hue Bar Color Block (Consistent Across Every View) ---------- */
  function renderColorBlock(prefix, col, compact) {
    const c = col || [230, 0, 46];
    const svH = compact ? 78 : 112;
    return `
      <div class="picker-wrap">
        <canvas id="${prefix}-sv" class="sv-canvas" style="height:${svH}px;" width="560" height="${svH * 2}"></canvas>
        <canvas id="${prefix}-hue" class="hue-canvas" width="560" height="24"></canvas>
        <div class="color-readout">
          <div class="readout-top">
            <div id="${prefix}-chip" class="color-chip" style="background:${rgbStr(c)};"></div>
            <label class="readout-cell"><span>HEX</span><input id="${prefix}-hex" value="${hexStr(c)}" aria-label="Hex color" /></label>
          </div>
          <div class="readout-rgb">
            <label class="readout-cell"><span>R</span><input id="${prefix}-r" type="number" min="0" max="255" value="${c[0]}" /></label>
            <label class="readout-cell"><span>G</span><input id="${prefix}-g" type="number" min="0" max="255" value="${c[1]}" /></label>
            <label class="readout-cell"><span>B</span><input id="${prefix}-b" type="number" min="0" max="255" value="${c[2]}" /></label>
          </div>
        </div>
        <div class="swatch-bars">
          ${SWATCHES.map(sw => {
            const act = sw[0] === c[0] && sw[1] === c[1] && sw[2] === c[2];
            return `<button class="swatch-bar ${act ? 'active' : ''}" data-cb="${prefix}:${sw.join(',')}" style="background:${rgbStr(sw)};" type="button" aria-label="Color ${hexStr(sw)}"></button>`;
          }).join('')}
        </div>
      </div>`;
  }

  function bindColorBlock(root, prefix, curCol, onChange, onPreview) {
    const sv = document.getElementById(`${prefix}-sv`);
    const hb = document.getElementById(`${prefix}-hue`);
    const hexEl = document.getElementById(`${prefix}-hex`);
    const rEl = document.getElementById(`${prefix}-r`);
    const gEl = document.getElementById(`${prefix}-g`);
    const bEl = document.getElementById(`${prefix}-b`);
    const chip = document.getElementById(`${prefix}-chip`);
    let hsv = rgbToHsv(curCol[0], curCol[1], curCol[2]);

    if (sv && hb) {
      const sCtx = sv.getContext('2d');
      const hCtx = hb.getContext('2d');
      const SW = sv.width, SH = sv.height, HW = hb.width, HH = hb.height;
      const draw = () => {
        const [h, s, v] = hsv;
        sCtx.clearRect(0, 0, SW, SH);
        const gx = sCtx.createLinearGradient(0, 0, SW, 0);
        gx.addColorStop(0, '#ffffff'); gx.addColorStop(1, `hsl(${h},100%,50%)`);
        sCtx.fillStyle = gx; sCtx.fillRect(0, 0, SW, SH);
        const gy = sCtx.createLinearGradient(0, 0, 0, SH);
        gy.addColorStop(0, 'rgba(0,0,0,0)'); gy.addColorStop(1, '#000000');
        sCtx.fillStyle = gy; sCtx.fillRect(0, 0, SW, SH);
        const px = clamp(s * SW, 15, SW - 15), py = clamp((1 - v) * SH, 15, SH - 15);
        const rgb = hsvToRgb(h, s, v);
        sCtx.beginPath(); sCtx.arc(px, py, 11, 0, Math.PI * 2); sCtx.fillStyle = rgbStr(rgb); sCtx.fill();
        sCtx.lineWidth = 3.5; sCtx.strokeStyle = '#ffffff'; sCtx.stroke();
        sCtx.beginPath(); sCtx.arc(px, py, 13, 0, Math.PI * 2); sCtx.lineWidth = 1.5; sCtx.strokeStyle = 'rgba(0,0,0,0.65)'; sCtx.stroke();

        hCtx.clearRect(0, 0, HW, HH);
        const hg = hCtx.createLinearGradient(0, 0, HW, 0);
        hg.addColorStop(0, '#ff0000'); hg.addColorStop(1 / 6, '#ffff00'); hg.addColorStop(2 / 6, '#00ff00');
        hg.addColorStop(3 / 6, '#00ffff'); hg.addColorStop(4 / 6, '#0000ff'); hg.addColorStop(5 / 6, '#ff00ff'); hg.addColorStop(1, '#ff0000');
        hCtx.fillStyle = hg; hCtx.fillRect(0, 0, HW, HH);
        const hx = clamp((h / 360) * HW, 5, HW - 5);
        hCtx.fillStyle = '#ffffff'; hCtx.fillRect(hx - 4, 0, 8, HH);
        hCtx.strokeStyle = 'rgba(0,0,0,0.75)'; hCtx.lineWidth = 2; hCtx.strokeRect(hx - 4, 1, 8, HH - 2);
      };
      const sync = (commit) => {
        draw();
        const rgb = hsvToRgb(hsv[0], hsv[1], hsv[2]);
        if (chip) chip.style.background = rgbStr(rgb);
        if (rEl && gEl && bEl) { rEl.value = rgb[0]; gEl.value = rgb[1]; bEl.value = rgb[2]; }
        if (hexEl) hexEl.value = hexStr(rgb);
        if (onPreview) onPreview(rgb);
        if (commit) onChange(rgb);
      };
      sv.onpointerdown = e => {
        sv.setPointerCapture(e.pointerId);
        ui.draggingWheel = true;
        const pick = (ev, c) => { const r = sv.getBoundingClientRect(); hsv[1] = clamp((ev.clientX - r.left) / r.width, 0, 1); hsv[2] = clamp(1 - (ev.clientY - r.top) / r.height, 0, 1); sync(c); };
        pick(e, false);
        sv.onpointermove = ev => pick(ev, false);
        sv.onpointerup = ev => { ui.draggingWheel = false; sv.onpointermove = null; sv.onpointerup = null; pick(ev, true); };
      };
      hb.onpointerdown = e => {
        hb.setPointerCapture(e.pointerId);
        ui.draggingWheel = true;
        const pick = (ev, c) => { const r = hb.getBoundingClientRect(); hsv[0] = clamp(((ev.clientX - r.left) / r.width) * 360, 0, 359.9); sync(c); };
        pick(e, false);
        hb.onpointermove = ev => pick(ev, false);
        hb.onpointerup = ev => { ui.draggingWheel = false; hb.onpointermove = null; hb.onpointerup = null; pick(ev, true); };
      };
      draw();
    }
    if (hexEl) hexEl.onchange = () => { const parsed = parseHex(hexEl.value); if (parsed) onChange(parsed); };
    const pushRgb = () => {
      if (!rEl || !gEl || !bEl) return;
      onChange([clamp(parseInt(rEl.value, 10) || 0, 0, 255), clamp(parseInt(gEl.value, 10) || 0, 0, 255), clamp(parseInt(bEl.value, 10) || 0, 0, 255)]);
    };
    [rEl, gEl, bEl].forEach(el => { if (el) el.onchange = pushRgb; });
    root.querySelectorAll(`[data-cb^="${prefix}:"]`).forEach(btn => {
      btn.onclick = () => onChange(btn.dataset.cb.slice(prefix.length + 1).split(',').map(Number));
    });
  }

  /* ---------- View 2: Macros Studio ---------- */
  function renderMacros(ws) {
    const macros = state.macros || [];
    const kbDev = (state.devices || []).find(d => d.capabilities && d.capabilities.key_remap);
    const mouseDev = (state.devices || []).find(d => d.capabilities && d.capabilities.mouse_buttons);
    const totalMs = ui.macroSteps.reduce((acc, s) => acc + (s.delay_ms || 0), 0);

    ws.innerHTML = `
      <header class="ws-header">
        <div class="ws-title-group">
          <img class="ws-brand-logo" src="/asus/icn_macro.svg" alt="" style="filter:var(--ico-filter);height:16px;" />
          <h1 class="ws-title">Macros</h1>
          <span class="ws-meta">${plural(macros.length, 'saved macro')}</span>
        </div>
        <div class="ws-actions">
          <button id="macro-new" class="btn sm ghost" type="button">+ New</button>
          <button id="macro-save" class="btn sm primary" type="button" ${!ui.macroName.trim() || ui.macroSteps.length === 0 ? 'disabled' : ''}>Save Macro</button>
        </div>
      </header>

      <div class="macro-shell">
        <aside class="macro-sidebar">
          <div class="sec-label">Library</div>
          ${macros.map(m => {
            const active = ui.selectedMacroId === m.id;
            return `<button class="macro-item ${active ? 'active' : ''}" data-pick-macro="${esc(m.id)}" type="button">
              <div style="min-width:0;">
                <div style="font-size:13px;font-weight:600;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${esc(m.name)}</div>
                <div class="muted" style="font-size:11px;margin-top:1px;">${plural(m.steps.length, 'event')}</div>
              </div>
              <span class="btn ghost icon-btn macro-item-del" data-del-macro="${esc(m.id)}" title="Delete macro">×</span>
            </button>`;
          }).join('') || `
            <div class="macro-empty">
              <img class="macro-empty-ico" src="/asus/icn_macro.svg" alt="" />
              <div class="macro-empty-title">No Saved Macros</div>
              <div class="macro-empty-sub">Record keys or compose a sequence on the right, then click Save Macro.</div>
            </div>`}
        </aside>

        <div class="macro-editor">
          <div class="macro-hero">
            <div class="macro-hero-top">
              <div class="macro-title-wrap">
                <input id="macro-name" class="macro-title-input" placeholder="Untitled Macro" value="${esc(ui.macroName)}" aria-label="Macro name" />
                <span class="mono muted" style="font-size:11px;">${ui.macroSteps.length}/60 events · ${totalMs} ms total</span>
              </div>
              <div class="row" style="gap:8px;flex-shrink:0;">
                <button id="macro-rec" class="btn sm ${ui.recording ? 'recording' : ''}" type="button"><span class="rec-dot"></span>${ui.recording ? 'Stop Recording' : 'Record Keys'}</button>
                <button id="macro-preview" class="btn sm" type="button" ${ui.macroSteps.length === 0 ? 'disabled' : ''}>▶ Preview</button>
                <button id="macro-clear" class="btn sm ghost" type="button" ${ui.macroSteps.length === 0 ? 'disabled' : ''}>Clear</button>
              </div>
            </div>

            <div class="macro-composer">
              <span class="sec-label" style="margin:0 2px 0 4px;">Insert</span>
              <select id="macro-add-key" class="select sm" style="width:146px;" aria-label="Key to insert">
                ${[...KB_KEYS, ...KB_MEDIA].map(([c, n]) => `<option value="${c}" ${c === ui.macroAddKey ? 'selected' : ''}>${esc(n)}</option>`).join('')}
              </select>
              <label class="delay-pill" title="Delay after event in milliseconds">
                <input id="macro-add-delay" type="number" min="0" max="5000" step="5" value="${ui.macroAddDelay}" aria-label="Delay in ms" />
                <span>ms</span>
              </label>
              <div class="seg" role="group" aria-label="Insert event type">
                <button id="macro-tap" class="seg-btn" type="button">+ Tap</button>
                <button id="macro-down" class="seg-btn" type="button">+ Down</button>
                <button id="macro-up" class="seg-btn" type="button">+ Up</button>
              </div>
              <label class="switch" style="margin-inline-start:auto;">
                <input id="macro-fixed" type="checkbox" ${ui.macroFixedDelay ? 'checked' : ''} />
                <span class="switch-track"></span>
                <span>Fixed ${ui.macroAddDelay}ms</span>
              </label>
            </div>
          </div>

          ${ui.macroSteps.length > 0 ? `
            <div class="macro-timeline-card">
              <div class="row-between" style="margin-bottom:7px;">
                <span class="sec-label" style="margin:0;">Timing Timeline</span>
                <span class="mono muted" style="font-size:10.5px;">${totalMs} ms</span>
              </div>
              <div class="macro-track">
                ${ui.macroSteps.map((st, idx) => {
                  const weight = Math.max(12, (st.delay_ms || 15));
                  return `<div class="macro-seg ${st.press ? 'down' : 'up'}" data-tl-idx="${idx}" style="flex:${weight} 1 0;" title="${st.press ? 'DOWN' : 'UP'} ${esc(kbKeyName(st.key))} (${st.delay_ms}ms)">${st.press ? '↓' : '↑'}${esc(kbKeyName(st.key))}</div>`;
                }).join('')}
              </div>
              <div class="macro-ruler">
                <span>0 ms</span>
                <span>${Math.round(totalMs / 2)} ms</span>
                <span>${totalMs} ms</span>
              </div>
            </div>` : ''}

          <div class="step-table">
            <div class="step-row head">
              <span>#</span><span>Event</span><span>Key</span><span style="text-align:right;padding-right:24px;">Delay</span><span></span>
            </div>
            ${ui.macroSteps.map((st, idx) => `
              <div class="step-row" data-step-row="${idx}">
                <span class="mono muted" style="font-size:11.5px;">${idx + 1}</span>
                <span class="dir-pill ${st.press ? 'down' : 'up'}">${st.press ? 'DOWN' : 'UP'}</span>
                <span style="font-weight:600;">${esc(kbKeyName(st.key))}</span>
                <div class="row" style="gap:4px;justify-content:flex-end;flex-wrap:nowrap;">
                  <input class="step-delay-inp" data-step-delay="${idx}" type="number" min="0" max="5000" step="5" value="${st.delay_ms}" aria-label="Step ${idx + 1} delay" />
                  <span class="mono muted" style="font-size:10.5px;">ms</span>
                </div>
                <button class="btn ghost icon-btn step-rm-btn" data-step-rm="${idx}" type="button" title="Remove step">×</button>
              </div>`).join('') || '<div class="muted" style="padding:32px;text-align:center;font-size:12.5px;">Click Record Keys and type on your keyboard, or insert events from the bar above.</div>'}
          </div>

          <div class="macro-dock">
            <div class="sec-label" style="margin-bottom:8px;">Hardware Assignment</div>
            <div class="hw-bind-grid">
              ${kbDev ? `
                <div class="hw-bind-card">
                  <div class="hw-bind-head">
                    <div class="row" style="gap:7px;">
                      ${renderBrandBadge(kbDev.brand, false)}
                      <span class="hw-bind-name">${esc(kbDev.name)}</span>
                    </div>
                    <span class="hw-bind-sub">Onboard flash</span>
                  </div>
                  <div class="hw-bind-row">
                    <select id="macro-kb-key" class="select sm" style="flex:1;min-width:0;">
                      ${FALCHION_KEYS.filter(k => k.r > 0).map(k => `<option value="${k.r}" ${k.r === ui.macroBindKbKey ? 'selected' : ''}>Key: ${esc(k.l)}</option>`).join('')}
                    </select>
                    <button id="macro-flash-kb" class="btn sm" type="button" ${ui.macroSteps.length === 0 ? 'disabled' : ''}>Write Flash</button>
                  </div>
                </div>` : ''}
              ${mouseDev ? `
                <div class="hw-bind-card">
                  <div class="hw-bind-head">
                    <div class="row" style="gap:7px;">
                      ${renderBrandBadge(mouseDev.brand, false)}
                      <span class="hw-bind-name">${esc(mouseDev.name)}</span>
                    </div>
                    <span class="hw-bind-sub">F14-F20 trigger</span>
                  </div>
                  <div class="hw-bind-row">
                    <select id="macro-ms-slot" class="select sm" style="flex:1;min-width:0;">
                      ${MOUSE_SLOTS.filter(s => s.slot !== 0).map(s => `<option value="${s.slot}" ${s.slot === ui.macroBindMouseSlot ? 'selected' : ''}>${esc(s.name)}</option>`).join('')}
                    </select>
                    <button id="macro-bind-ms" class="btn sm" type="button" ${!ui.selectedMacroId ? 'disabled' : ''}>Bind Button</button>
                  </div>
                </div>` : ''}
            </div>
          </div>
        </div>
      </div>
    `;

    ws.querySelectorAll('[data-pick-macro]').forEach(btn => {
      btn.onclick = e => {
        if (e.target.closest('[data-del-macro]')) return;
        const m = macros.find(x => x.id === btn.dataset.pickMacro);
        if (m) {
          ui.recording = false;
          ui.selectedMacroId = m.id;
          ui.macroName = m.name;
          ui.macroSteps = m.steps.map(s => ({ ...s }));
          render();
        }
      };
    });
    ws.querySelectorAll('[data-del-macro]').forEach(btn => {
      btn.onclick = e => {
        e.stopPropagation();
        const id = btn.dataset.delMacro;
        if (ui.selectedMacroId === id) ui.selectedMacroId = '';
        ipc('deleteMacro', { id });
      };
    });

    document.getElementById('macro-new').onclick = () => {
      ui.recording = false;
      ui.selectedMacroId = '';
      ui.macroName = `Macro ${macros.length + 1}`;
      ui.macroSteps = [];
      render();
    };
    document.getElementById('macro-name').oninput = e => {
      ui.macroName = e.target.value;
      const saveBtn = document.getElementById('macro-save');
      if (saveBtn) saveBtn.disabled = !ui.macroName.trim() || ui.macroSteps.length === 0;
    };
    document.getElementById('macro-save').onclick = () => {
      const id = ui.selectedMacroId || ('m-' + Date.now().toString(36));
      ui.selectedMacroId = id;
      ipc('saveMacro', { id, name: ui.macroName.trim(), steps: ui.macroSteps });
    };
    document.getElementById('macro-rec').onclick = () => {
      ui.recording = !ui.recording;
      ui.recLastTs = 0;
      render();
    };
    document.getElementById('macro-fixed').onchange = e => { ui.macroFixedDelay = e.target.checked; render(); };
    document.getElementById('macro-clear').onclick = () => { ui.recording = false; ui.macroSteps = []; render(); };
    const mPrev = document.getElementById('macro-preview');
    if (mPrev) {
      mPrev.onclick = () => {
        let elapsed = 0;
        ui.macroSteps.forEach((st, idx) => {
          setTimeout(() => {
            ws.querySelectorAll('.playing').forEach(el => el.classList.remove('playing'));
            const seg = ws.querySelector(`[data-tl-idx="${idx}"]`);
            const row = ws.querySelector(`[data-step-row="${idx}"]`);
            if (seg) seg.classList.add('playing');
            if (row) row.classList.add('playing');
          }, elapsed);
          elapsed += Math.max(90, Math.min(450, (st.delay_ms || 20) * 3));
        });
        setTimeout(() => ws.querySelectorAll('.playing').forEach(el => el.classList.remove('playing')), elapsed + 220);
      };
    }
    document.getElementById('macro-add-key').onchange = e => ui.macroAddKey = parseInt(e.target.value, 10);
    document.getElementById('macro-add-delay').onchange = e => ui.macroAddDelay = clamp(parseInt(e.target.value, 10) || 0, 0, 5000);
    document.getElementById('macro-tap').onclick = () => {
      if (ui.macroSteps.length + 2 <= 60) {
        ui.macroSteps.push({ key: ui.macroAddKey, press: true, delay_ms: ui.macroAddDelay }, { key: ui.macroAddKey, press: false, delay_ms: ui.macroAddDelay });
        render();
      }
    };
    document.getElementById('macro-down').onclick = () => {
      if (ui.macroSteps.length < 60) { ui.macroSteps.push({ key: ui.macroAddKey, press: true, delay_ms: ui.macroAddDelay }); render(); }
    };
    document.getElementById('macro-up').onclick = () => {
      if (ui.macroSteps.length < 60) { ui.macroSteps.push({ key: ui.macroAddKey, press: false, delay_ms: ui.macroAddDelay }); render(); }
    };
    ws.querySelectorAll('[data-step-delay]').forEach(inp => {
      inp.onchange = () => {
        const i = parseInt(inp.dataset.stepDelay, 10);
        if (ui.macroSteps[i]) ui.macroSteps[i].delay_ms = clamp(parseInt(inp.value, 10) || 0, 0, 5000);
      };
    });
    ws.querySelectorAll('[data-step-rm]').forEach(btn => {
      btn.onclick = () => { ui.macroSteps.splice(parseInt(btn.dataset.stepRm, 10), 1); render(); };
    });

    if (kbDev) {
      document.getElementById('macro-kb-key').onchange = e => ui.macroBindKbKey = parseInt(e.target.value, 10);
      document.getElementById('macro-flash-kb').onclick = () => ipc('keyboardMacro', { id: kbDev.id, source: ui.macroBindKbKey, steps: ui.macroSteps });
    }
    if (mouseDev) {
      document.getElementById('macro-ms-slot').onchange = e => ui.macroBindMouseSlot = parseInt(e.target.value, 10);
      document.getElementById('macro-bind-ms').onclick = () => {
        if (!ui.selectedMacroId) { showToast('Save the macro first'); return; }
        ipc('bindMouseMacro', { id: mouseDev.id, slot: ui.macroBindMouseSlot, macroId: ui.selectedMacroId });
      };
    }
  }

  /* ---------- View 3: ROG Falchion Ace ---------- */
  function renderFalchion(ws, dev) {
    const snap = (state.snapshots && state.snapshots[dev.id]) || null;
    const ds = deviceSettings(dev.id);
    const activeProf = snap && snap.profile != null ? snap.profile : 0;

    ws.innerHTML = `
      <header class="ws-header">
        <div class="ws-title-group">
          ${renderBrandBadge(dev.brand, false)}
          <h1 class="ws-title">${esc(dev.name)}</h1>
          <span class="ws-meta">68-key · Profile ${activeProf + 1}</span>
        </div>
        <div class="ws-actions">
          <div class="seg" role="group" aria-label="Onboard profile">
            ${[0, 1, 2, 3, 4, 5].map(p => `<button class="seg-btn ${activeProf === p ? 'active' : ''}" data-kb-prof="${p}" type="button">P${p + 1}</button>`).join('')}
          </div>
          <button id="kb-read" class="btn sm" type="button">Read Device</button>
        </div>
      </header>

      <nav class="subnav">
        ${[['remap', 'Key Mapping'], ['perkey', 'Per-Key RGB'], ['lighting', 'Hardware Lighting'], ['hotkeys', 'App Hotkeys']].map(([id, lbl]) =>
          `<button class="subtab ${ui.kbSubtab === id ? 'active' : ''}" data-kb-tab="${id}" type="button">${lbl}</button>`
        ).join('')}
      </nav>

      <div id="kb-body" style="flex:1;min-height:0;display:flex;flex-direction:column;overflow:hidden;"></div>
    `;

    ws.querySelectorAll('[data-kb-prof]').forEach(b => b.onclick = () => ipc('peripheralProfile', { id: dev.id, profile: parseInt(b.dataset.kbProf, 10) }));
    document.getElementById('kb-read').onclick = () => ipc('peripheralInspect', { id: dev.id });
    ws.querySelectorAll('[data-kb-tab]').forEach(b => b.onclick = () => { ui.captureMode = null; ui.kbSubtab = b.dataset.kbTab; render(); });

    const body = document.getElementById('kb-body');
    if (ui.kbSubtab === 'remap') {
      const macros = state.macros || [];
      if (!ui.kbMacroId && macros.length > 0) ui.kbMacroId = macros[0].id;
      body.innerHTML = `
        <div class="split-body">
          <div class="studio-col">
            <div class="studio-bar">
              <span class="sec-title">Select a key to remap or assign a macro</span>
              <span class="tag accent">Key: ${esc(kbKeyName(ui.kbSource))}</span>
            </div>
            <div class="studio-stage">
              <div class="kb-photo-wrap">
                ${(() => {
                  const kl = lightingForDevice(dev);
                  const isOff = !state.lights_enabled || kl.effect === 'Off';
                  const col = isOff ? [0, 0, 0] : (kl.color || [230, 0, 46]);
                  const fxCls = isOff ? 'fx-off' : fxClassFor(kl.effect);
                  const isSpec = kl.effect === 'Wave' || kl.effect === 'Spectrum' || kl.effect === 'Fade';
                  const lvl = isOff ? 0 : (isSpec ? 1 : Math.min(1, Math.max(col[0], col[1], col[2]) / 255));
                  return `
                    <div class="kb-photo-deck" style="--led-col:${rgbStr(col)};--led-lvl:${lvl.toFixed(2)};">
                      <img class="kb-photo-base" src="/asus/falchion_base.png" alt="ROG Falchion Ace" />
                      <div class="kb-photo-bloom ${fxCls}"></div>
                      <div class="kb-photo-leds ${fxCls}"></div>
                      ${!isOff ? '<div class="kb-edge-touchbar" title="Left-edge Touch Panel"></div>' : ''}
                      <div class="kb-hit-layer">
                        ${FALCHION_KEYS.map(k => {
                          const locked = k.r === 0;
                          const sel = !locked && ui.kbSource === k.r;
                          const customLbl = state.keyboard_key_labels && state.keyboard_key_labels[String(k.r)];
                          const shortSub = customLbl ? customLbl.replace(/^Macro:\s*/i, '').split(' ')[0].slice(0, 6) : '';
                          return `<button class="kb-hit ${locked ? 'locked' : ''} ${sel ? 'selected' : ''} ${customLbl ? 'has-custom' : ''}" data-kremap="${k.r}" title="${esc(customLbl ? `${k.l} -> ${customLbl}` : k.l)}" aria-label="${esc(k.l)}" style="left:${(k.x / 16) * 100}%;top:${(k.y / 5) * 100}%;width:${(k.w / 16) * 100}%;height:20%;" ${locked ? 'disabled' : ''} type="button">${shortSub ? `<span class="kb-hit-badge">${esc(shortSub)}</span>` : ''}</button>`;
                        }).join('')}
                      </div>
                    </div>`;
                })()}
                <div class="kb-photo-legend">
                  <span>CLICK ANY KEY TO REMAP · PRESS PHYSICAL KEYS TO TEST LIVE</span>
                  <span>LEFT EDGE: INTERACTIVE TOUCH PANEL</span>
                </div>
              </div>
            </div>

            <div class="studio-dock">
              <div class="sec-head" style="margin-bottom:10px;">
                <span class="sec-title">Quick Windows Shortcuts</span>
                <span class="mono muted" style="font-size:11px;">Writes directly to ${esc(kbKeyName(ui.kbSource))}</span>
              </div>
              <div class="shortcut-grid">
                ${KB_COMBO_PRESETS.map((c, idx) => `<button class="shortcut-btn" data-kb-preset-combo="${idx}" type="button">${esc(c.name)}</button>`).join('')}
              </div>
            </div>
          </div>

          <aside class="inspector-pane">
            <div>
              <div class="sec-label">Selected Key</div>
              <div class="row-between">
                <div class="obj-title azonix">${esc(kbKeyName(ui.kbSource))}</div>
                <span class="mono muted" style="font-size:11px;">0x${ui.kbSource.toString(16).toUpperCase()}</span>
              </div>
              ${state.keyboard_key_labels && state.keyboard_key_labels[String(ui.kbSource)] ? `<div class="muted" style="font-size:11.5px;margin-top:4px;">Assigned: <strong style="color:var(--accent);">${esc(state.keyboard_key_labels[String(ui.kbSource)])}</strong></div>` : '<div class="muted" style="font-size:11.5px;margin-top:4px;">Default hardware key</div>'}
            </div>

            <div class="cat-tabs">
              ${[
                ['key', 'Key', '/asus/icn_key.svg'],
                ['combo', 'Combo', '/asus/icn_shortcut.svg'],
                ['macro', 'Macro', '/asus/icn_macro.svg'],
                ['media', 'Media', '/asus/icn_media.svg'],
                ['default', 'Reset', '/asus/icn_default.svg'],
              ].map(([id, lbl, ico]) => `
                <button class="cat-btn ${ui.kbCat === id ? 'active' : ''}" data-kb-cat="${id}" type="button">
                  <img src="${ico}" alt="" /><span>${lbl}</span>
                </button>`).join('')}
            </div>

            <div class="divider"></div>

            ${ui.kbCat === 'key' ? `
              <div class="col">
                <div class="sec-label">Assign Single Key</div>
                <select id="kb-dst" class="select full">
                  ${KB_KEYS.map(([c, n]) => `<option value="${c}" ${c === ui.kbTarget ? 'selected' : ''}>${esc(n)}</option>`).join('')}
                </select>
                <button id="kb-cap-key" class="btn ${ui.captureMode === 'kb-key' ? 'recording' : ''}" type="button">${ui.captureMode === 'kb-key' ? 'Press any key…' : 'Capture Key Press'}</button>
                <button id="kb-apply-key" class="btn primary" type="button">Write Key Mapping</button>
              </div>` : ''}

            ${ui.kbCat === 'combo' ? `
              <div class="col">
                <div class="sec-label">Key Combination (up to 4 keys)</div>
                <div class="panel" style="padding:10px;text-align:center;">
                  <span class="mono" style="font-size:13px;font-weight:600;">${ui.kbComboKeys.map(kbKeyName).join(' + ') || 'None'}</span>
                </div>
                <button id="kb-cap-combo" class="btn ${ui.captureMode === 'kb-combo' ? 'recording' : ''}" type="button">${ui.captureMode === 'kb-combo' ? 'Press shortcut now…' : 'Record Shortcut'}</button>
                <button id="kb-apply-combo" class="btn primary" type="button" ${ui.kbComboKeys.length === 0 ? 'disabled' : ''}>Write Shortcut to Flash</button>
              </div>` : ''}

            ${ui.kbCat === 'macro' ? `
              <div class="col">
                <div class="sec-label">Assign Saved Macro</div>
                ${macros.length > 0 ? `
                  <select id="kb-macro-pick" class="select full">
                    ${macros.map(m => `<option value="${esc(m.id)}" ${m.id === ui.kbMacroId ? 'selected' : ''}>${esc(m.name)} (${plural(m.steps.length, 'event')})</option>`).join('')}
                  </select>
                  <button id="kb-apply-macro" class="btn primary" type="button">Write Macro to Flash</button>
                ` : '<div class="muted" style="font-size:12px;">No saved macros yet.</div>'}
                <button id="kb-open-macros" class="btn" type="button">Open Macro Studio</button>
              </div>` : ''}

            ${ui.kbCat === 'media' ? `
              <div class="col">
                <div class="sec-label">Multimedia Function</div>
                <select id="kb-media-dst" class="select full">
                  ${KB_MEDIA.map(([c, n]) => `<option value="${c}">${esc(n)}</option>`).join('')}
                </select>
                <button id="kb-apply-media" class="btn primary" type="button">Write Media Key</button>
              </div>` : ''}

            ${ui.kbCat === 'default' ? `
              <div class="col">
                <div class="sec-label">Restore Key Default</div>
                <div class="muted" style="font-size:12px;">Rebinds ${esc(kbKeyName(ui.kbSource))} back to its standard key code.</div>
                <button id="kb-apply-default" class="btn primary" type="button">Restore Default Key</button>
              </div>` : ''}
          </aside>
        </div>
      `;

      body.querySelectorAll('[data-kremap]').forEach(b => b.onclick = () => { ui.kbSource = parseInt(b.dataset.kremap, 10); render(); });
      body.querySelectorAll('[data-kb-cat]').forEach(b => b.onclick = () => { ui.captureMode = null; ui.kbCat = b.dataset.kbCat; render(); });
      body.querySelectorAll('[data-kb-preset-combo]').forEach(b => b.onclick = () => {
        const pr = KB_COMBO_PRESETS[parseInt(b.dataset.kbPresetCombo, 10)];
        if (pr) ipc('keyboardCombo', { id: dev.id, source: ui.kbSource, keys: pr.keys, label: pr.name });
      });

      const dst = document.getElementById('kb-dst');
      if (dst) dst.onchange = () => ui.kbTarget = parseInt(dst.value, 10);
      const capK = document.getElementById('kb-cap-key');
      if (capK) capK.onclick = () => { ui.captureMode = ui.captureMode === 'kb-key' ? null : 'kb-key'; render(); };
      const appK = document.getElementById('kb-apply-key');
      if (appK) appK.onclick = () => ipc('keyboardBinding', { id: dev.id, source: ui.kbSource, destination: ui.kbTarget, label: kbKeyName(ui.kbTarget) });

      const capC = document.getElementById('kb-cap-combo');
      if (capC) capC.onclick = () => { ui.captureMode = ui.captureMode === 'kb-combo' ? null : 'kb-combo'; render(); };
      const appC = document.getElementById('kb-apply-combo');
      if (appC) appC.onclick = () => ipc('keyboardCombo', { id: dev.id, source: ui.kbSource, keys: ui.kbComboKeys, label: ui.kbComboKeys.map(kbKeyName).join('+') });

      const mp = document.getElementById('kb-macro-pick');
      if (mp) mp.onchange = () => ui.kbMacroId = mp.value;
      const am = document.getElementById('kb-apply-macro');
      if (am) am.onclick = () => {
        const m = macros.find(x => x.id === ui.kbMacroId);
        if (m) ipc('keyboardMacro', { id: dev.id, source: ui.kbSource, steps: m.steps, label: `Macro: ${m.name}` });
      };
      const om = document.getElementById('kb-open-macros');
      if (om) om.onclick = () => { ui.nav = 'macros'; render(); };

      const appM = document.getElementById('kb-apply-media');
      if (appM) appM.onclick = () => ipc('keyboardBinding', { id: dev.id, source: ui.kbSource, destination: parseInt(document.getElementById('kb-media-dst').value, 10) });

      const appD = document.getElementById('kb-apply-default');
      if (appD) appD.onclick = () => ipc('keyboardBinding', { id: dev.id, source: ui.kbSource, destination: ui.kbSource });

    } else if (ui.kbSubtab === 'perkey') {
      const customLeds = ds.leds || FALCHION_KEYS.map(() => activeProfile().global.color || [230, 0, 46]);
      const selGain = (state.keyboard_gains && state.keyboard_gains[String(ui.kbSelectedLed)]) || { r: 1, g: 1, b: 1 };
      const selKeyObj = FALCHION_KEYS.find(k => k.c === ui.kbSelectedLed) || FALCHION_KEYS[1];
      const kbBriPct = Math.round((state.keyboard_brightness ?? 1) * 100);

      body.innerHTML = `
        <div class="split-body">
          <div class="studio-col">
            <div class="studio-bar">
              <span class="sec-title">Per-Key Lighting</span>
              <span class="mono muted" style="font-size:11px;">Click or drag directly across keycaps · Selected: ${esc(selKeyObj.l)}</span>
            </div>

            <div class="studio-stage">
              <div class="kb-photo-wrap">
                <div class="kb-photo-deck">
                  <img class="kb-photo-base" src="/asus/falchion_base.png" alt="ROG Falchion Ace" />
                  <div class="kb-hit-layer" id="perkey-grid">
                    ${FALCHION_KEYS.map((k, idx) => {
                      const col = state.white_test ? [255, 255, 255] : (customLeds[idx] || [230, 0, 46]);
                      return `<button class="kb-hit perkey ${ui.kbSelectedLed === k.c ? 'selected' : ''}" data-kidx="${idx}" data-kcode="${k.c}" title="${esc(k.l)} (${hexStr(col)})" aria-label="${esc(k.l)}" style="--kcol:${rgbStr(col)};left:${(k.x / 16) * 100}%;top:${(k.y / 5) * 100}%;width:${(k.w / 16) * 100}%;height:20%;" type="button"></button>`;
                    }).join('')}
                  </div>
                </div>
                <div class="kb-photo-legend">
                  <span>PAINT DIRECTLY ON HARDWARE KEYCAPS</span>
                  <span>BRIGHTNESS: ${kbBriPct}%</span>
                </div>
              </div>
            </div>

            <div class="studio-dock">
              <div class="sec-head" style="margin-bottom:8px;">
                <span class="sec-title">LED Calibration · Key ${esc(selKeyObj.l)}</span>
                <div class="row" style="gap:12px;">
                  <label class="switch" style="font-size:11.5px;">
                    <input id="kb-white" type="checkbox" ${state.white_test ? 'checked' : ''} />
                    <span class="switch-track"></span>
                    <span>White Test</span>
                  </label>
                  <button id="kb-reset-gain" class="btn sm" type="button">Reset Gain</button>
                </div>
              </div>
              <div style="display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:18px;">
                ${[['r', 'Red Gain', selGain.r], ['g', 'Green Gain', selGain.g], ['b', 'Blue Gain', selGain.b]].map(([ch, lbl, val]) => `
                  <div class="col" style="gap:4px;">
                    <div class="row-between">
                      <span class="sec-label" style="margin:0;">${lbl}</span>
                      <span class="mono" style="font-size:11px;">${Math.round(val * 100)}%</span>
                    </div>
                    <input data-gain="${ch}" type="range" min="20" max="100" step="2" value="${Math.round(val * 100)}" />
                  </div>`).join('')}
              </div>
            </div>
          </div>

          <aside class="inspector-pane">
            <div>
              <div class="sec-label" style="margin-bottom:2px;">Per-Key Brush</div>
              <div class="obj-title">Keycap Painter</div>
            </div>
            ${renderColorBlock('kb-brush', ui.kbPaintColor, false)}
            <div class="row" style="gap:6px;">
              <button id="kb-fill" class="btn primary sm" style="flex:1;" type="button">Fill All Keys</button>
              <button id="kb-sync" class="btn sm" style="flex:1;" type="button">Return to Sync</button>
            </div>
            <div class="divider"></div>
            <div>
              <div class="row-between" style="margin-bottom:4px;">
                <span class="sec-label" style="margin:0;">Keyboard Brightness</span>
                <span class="mono" style="font-size:11.5px;">${kbBriPct}%</span>
              </div>
              <input id="kb-bri" type="range" min="10" max="100" step="5" value="${kbBriPct}" />
            </div>
          </aside>
        </div>
      `;

      let painting = false;
      const paintKey = btn => {
        const idx = parseInt(btn.dataset.kidx, 10);
        ui.kbSelectedLed = parseInt(btn.dataset.kcode, 10);
        const nextLeds = customLeds.map(c => [...c]);
        nextLeds[idx] = [...ui.kbPaintColor];
        ipc('setKeyboardLeds', { id: dev.id, leds: nextLeds });
      };
      body.querySelectorAll('#perkey-grid [data-kidx]').forEach(btn => {
        btn.onpointerdown = () => { painting = true; paintKey(btn); };
        btn.onpointerenter = () => { if (painting) paintKey(btn); };
      });
      window.addEventListener('pointerup', () => { painting = false; }, { once: true });
      bindColorBlock(body, 'kb-brush', ui.kbPaintColor, c => { ui.kbPaintColor = c; render(); });
      document.getElementById('kb-fill').onclick = () => ipc('setKeyboardLeds', { id: dev.id, leds: FALCHION_KEYS.map(() => [...ui.kbPaintColor]) });
      document.getElementById('kb-sync').onclick = () => ipc('setKeyboardLeds', { id: dev.id, leds: null });
      document.getElementById('kb-bri').onchange = e => ipc('setKeyboardBrightness', { value: parseInt(e.target.value, 10) / 100 });
      document.getElementById('kb-white').onchange = e => ipc('setKeyboardWhiteTest', { enabled: e.target.checked });
      body.querySelectorAll('[data-gain]').forEach(sl => {
        sl.onchange = () => {
          const g = { r: selGain.r, g: selGain.g, b: selGain.b };
          g[sl.dataset.gain] = parseInt(sl.value, 10) / 100;
          ipc('setKeyboardGain', { code: ui.kbSelectedLed, ...g });
        };
      });
      document.getElementById('kb-reset-gain').onclick = () => ipc('resetKeyboardGain', { code: ui.kbSelectedLed });

    } else if (ui.kbSubtab === 'lighting') {
      const nl = ui.kbNative;
      const mMeta = KB_NATIVE_MODES.find(m => m.id === nl.mode) || KB_NATIVE_MODES[0];
      const fxPreview = nl.mode === 1 ? 'fx-breathing' : nl.mode === 2 ? 'fx-spectrum' : nl.mode === 3 ? 'fx-wave' : nl.mode === 6 ? 'fx-starry' : 'fx-static';
      const lvl = clamp((nl.brightness ?? 100) / 100, 0, 1);
      body.innerHTML = `
        <div class="split-body">
          <div class="preview-hero">
            <img class="dev-brand-corner" src="/asus/logo_rog.png" alt="" style="top:18px;left:22px;height:14px;" />
            ${renderDeviceVisual(dev, nl.colors[0], fxPreview, lvl)}
            <div class="preview-caption">
              <span>ONBOARD MODE: <strong>${esc(mMeta.name.toUpperCase())}</strong></span>
              <span>COLOR: <strong id="kb-nat-cap-hex">${hexStr(nl.colors[0])}</strong></span>
              <span>BRIGHTNESS: <strong id="kb-nat-cap-br">${nl.brightness}%</strong></span>
              <span>SPEED: <strong>${['SLOW', 'MEDIUM', 'FAST'][nl.speed] || 'MEDIUM'}</strong></span>
            </div>
          </div>

          <aside class="inspector-pane">
            <div class="row-between">
              <div>
                <div class="sec-label" style="margin-bottom:2px;">Onboard Flash</div>
                <div class="obj-title">Hardware Effects</div>
              </div>
              <button id="kb-nat-apply" class="btn primary sm" type="button">Apply</button>
            </div>

            <div>
              <div class="sec-label">Effect Mode</div>
              <div class="fx-grid">
                ${KB_NATIVE_MODES.map(m => `
                  <button class="fx-btn ${nl.mode === m.id ? 'active' : ''}" data-knmode="${m.id}" type="button">
                    <img src="${m.icon}" alt="" /><span>${esc(m.name)}</span>
                  </button>`).join('')}
              </div>
            </div>

            <div class="divider"></div>
            <div>
              <div class="sec-label">Primary Color</div>
              ${renderColorBlock('kb-nat', nl.colors[0], true)}
            </div>

            <div class="divider"></div>
            <div class="col" style="gap:10px;">
              <div>
                <div class="row-between" style="margin-bottom:4px;">
                  <span class="sec-label" style="margin:0;">Brightness</span>
                  <span id="kb-nat-br-val" class="mono muted" style="font-size:11.5px;">${nl.brightness}%</span>
                </div>
                <input id="kb-nat-br" type="range" min="0" max="100" step="5" value="${nl.brightness}" aria-label="Onboard brightness" />
              </div>
              <div class="row-between">
                <span class="sec-label" style="margin:0;">Speed</span>
                <div class="seg">
                  ${['Slow', 'Medium', 'Fast'].map((lbl, idx) => `<button class="seg-btn ${nl.speed === idx ? 'active' : ''}" data-knsp="${idx}" type="button">${lbl}</button>`).join('')}
                </div>
              </div>
            </div>
          </aside>
        </div>
      `;
      const previewKbNat = (col, bri) => {
        const l = clamp(bri / 100, 0, 1).toFixed(2);
        body.querySelectorAll('.preview-hero .hw-led, .preview-hero .hw-led-bloom').forEach(el => {
          el.style.setProperty('--led-col', rgbStr(col));
          el.style.setProperty('--led-lvl', l);
        });
        const hx = document.getElementById('kb-nat-cap-hex');
        if (hx) hx.textContent = hexStr(col);
        const brCap = document.getElementById('kb-nat-cap-br');
        if (brCap) brCap.textContent = `${bri}%`;
        const brVal = document.getElementById('kb-nat-br-val');
        if (brVal) brVal.textContent = `${bri}%`;
      };
      body.querySelectorAll('[data-knmode]').forEach(b => b.onclick = () => { nl.mode = parseInt(b.dataset.knmode, 10); render(); });
      body.querySelectorAll('[data-knsp]').forEach(b => b.onclick = () => { nl.speed = parseInt(b.dataset.knsp, 10); render(); });
      bindColorBlock(body, 'kb-nat', nl.colors[0], c => { nl.colors[0] = c; render(); }, c => previewKbNat(c, nl.brightness));
      const kbNatBr = document.getElementById('kb-nat-br');
      kbNatBr.oninput = e => previewKbNat(nl.colors[0], parseInt(e.target.value, 10));
      kbNatBr.onchange = e => { nl.brightness = parseInt(e.target.value, 10); render(); };
      document.getElementById('kb-nat-apply').onclick = () => ipc('peripheralLighting', { id: dev.id, lighting: nl });

    } else {
      const configured = (state.launch_apps || []).filter(p => p && p.trim()).length;
      body.innerHTML = `
        <div class="split-body">
          <div class="studio-col">
            <div class="studio-bar">
              <span class="sec-title">Global App Launch Hotkeys</span>
              <span class="mono muted" style="font-size:11px;">${configured} of 4 slots assigned</span>
            </div>
            <div class="hotkey-list">
              <div class="hotkey-row head">
                <span>Shortcut</span>
                <span>Executable Path (.exe)</span>
              </div>
              ${[0, 1, 2, 3].map(slot => `
                <div class="hotkey-row">
                  <span class="mono" style="font-size:12px;font-weight:600;">Ctrl+Shift+Alt+F${slot + 1}</span>
                  <input class="input full mono" data-launch="${slot}" placeholder="C:\\Program Files\\...\\app.exe" value="${esc((state.launch_apps || [])[slot] || '')}" />
                </div>`).join('')}
            </div>
          </div>

          <aside class="inspector-pane">
            <div>
              <div class="sec-label">Launcher Service</div>
              <div class="row-between">
                <strong style="font-size:14px;">Global Hotkeys</strong>
                <span class="tag ${state.launcher_active ? 'ok' : ''}">${state.launcher_active ? 'Active' : 'Idle'}</span>
              </div>
            </div>
            <button id="kb-launch-toggle" class="btn ${state.launcher_active ? '' : 'primary'}" type="button">${state.launcher_active ? 'Disable Hotkeys' : 'Enable Hotkeys'}</button>
            <div class="divider"></div>
            <div class="muted" style="font-size:12px;line-height:1.5;">Bind any Falchion Ace key to <span class="mono">Ctrl+Shift+Alt+F1..F4</span> in Key Mapping to launch local tools instantly without background bloat.</div>
          </aside>
        </div>
      `;
      body.querySelectorAll('[data-launch]').forEach(inp => inp.onchange = () => ipc('setLaunchApp', { slot: parseInt(inp.dataset.launch, 10), path: inp.value.trim() }));
      document.getElementById('kb-launch-toggle').onclick = () => ipc('toggleLauncher', { active: !state.launcher_active });
    }
  }

  /* ---------- View 4: ROG Gladius III Wireless ---------- */
  function renderGladius(ws, dev) {
    const snap = (state.snapshots && state.snapshots[dev.id]) || null;
    const activeProf = snap && snap.profile != null ? snap.profile : 0;
    const bat = snap && snap.battery != null ? `${snap.battery}%${snap.charging ? ' · Charging' : ''}` : 'Not read yet';

    ws.innerHTML = `
      <header class="ws-header">
        <div class="ws-title-group">
          ${renderBrandBadge(dev.brand, false)}
          <h1 class="ws-title">${esc(dev.name)}</h1>
          <span class="ws-meta">Battery ${esc(bat)}</span>
        </div>
        <div class="ws-actions">
          <div class="seg" role="group" aria-label="Onboard profile">
            ${[0, 1, 2, 3, 4].map(p => `<button class="seg-btn ${activeProf === p ? 'active' : ''}" data-mprof="${p}" type="button">P${p + 1}</button>`).join('')}
          </div>
          <button id="ms-read" class="btn sm" type="button">Read Device</button>
        </div>
      </header>

      <nav class="subnav">
        ${[['buttons', 'Buttons'], ['performance', 'Performance'], ['lighting', 'Lighting'], ['power', 'Power']].map(([id, lbl]) =>
          `<button class="subtab ${ui.mouseSubtab === id ? 'active' : ''}" data-mtab="${id}" type="button">${lbl}</button>`
        ).join('')}
      </nav>

      <div id="ms-body" style="flex:1;min-height:0;display:flex;flex-direction:column;overflow:hidden;"></div>
    `;

    ws.querySelectorAll('[data-mprof]').forEach(b => b.onclick = () => ipc('peripheralProfile', { id: dev.id, profile: parseInt(b.dataset.mprof, 10) }));
    document.getElementById('ms-read').onclick = () => ipc('peripheralInspect', { id: dev.id });
    ws.querySelectorAll('[data-mtab]').forEach(b => b.onclick = () => { ui.captureMode = null; ui.mouseSubtab = b.dataset.mtab; render(); });

    const body = document.getElementById('ms-body');
    if (ui.mouseSubtab === 'buttons') {
      const bindings = (snap && snap.bindings) || [0x1f0, 0x1f1, 0x1f2, 0x1e4, 0x1e5, 0x1e6, 0x1e8, 0x1e9];
      const viewSlots = MOUSE_SLOTS.filter(s => s.view === ui.mouseView);
      if (!viewSlots.some(s => s.slot === ui.mouseSlot)) {
        const editable = viewSlots.find(s => s.slot !== 0) || viewSlots[0];
        if (editable) ui.mouseSlot = editable.slot;
      }
      const leftCols = viewSlots.filter(s => s.col === 'left');
      const rightCols = viewSlots.filter(s => s.col === 'right');
      const selMeta = MOUSE_SLOTS.find(s => s.slot === ui.mouseSlot) || MOUSE_SLOTS[0];
      const macros = state.macros || [];
      if (!ui.mouseMacroId && macros.length > 0) ui.mouseMacroId = macros[0].id;

      body.innerHTML = `
        <div class="split-body">
          <div class="studio-col">
            <div class="studio-bar">
              <span class="sec-title">Button Map</span>
              <div class="seg" role="group" aria-label="Mouse view">
                <button class="seg-btn ${ui.mouseView === 'top' ? 'active' : ''}" data-mview="top" type="button">Top View</button>
                <button class="seg-btn ${ui.mouseView === 'side' ? 'active' : ''}" data-mview="side" type="button">Left Side</button>
              </div>
            </div>

            <div class="mouse-canvas">
              <div class="mouse-diagram">
                ${renderGladiusLeaders(ui.mouseView, ui.mouseSlot)}
                <div class="callout-col">
                  ${leftCols.map(s => `
                    <button class="callout-item ${ui.mouseSlot === s.slot ? 'active' : ''}" data-mslot="${s.slot}" type="button">
                      <span class="callout-title">${esc(s.name)}</span>
                      <span class="callout-val">${esc(mouseActionName(bindings[s.slot], s.slot))}</span>
                    </button>`).join('')}
                </div>

                <div class="gladius-stage-wrap">
                  ${renderGladiusStage(ui.mouseView, ui.mouseSlot)}
                </div>

                <div class="callout-col">
                  ${rightCols.map(s => `
                    <button class="callout-item ${ui.mouseSlot === s.slot ? 'active' : ''}" data-mslot="${s.slot}" type="button">
                      <span class="callout-title">${esc(s.name)}</span>
                      <span class="callout-val">${esc(mouseActionName(bindings[s.slot], s.slot))}</span>
                    </button>`).join('')}
                </div>
              </div>
            </div>
          </div>

          <aside class="inspector-pane">
            <div>
              <div class="sec-label">Selected Button</div>
              <div class="row-between">
                <div class="obj-title azonix">${esc(selMeta.name)}</div>
                <span class="tag">Slot ${selMeta.slot + 1}</span>
              </div>
              <div class="muted" style="font-size:11.5px;margin-top:4px;">Current: <strong style="color:var(--ink);">${esc(mouseActionName(bindings[selMeta.slot], selMeta.slot))}</strong></div>
            </div>

            ${selMeta.slot === 0 ? `
              <div class="muted" style="font-size:12px;">Primary Left Click stays protected so you cannot lock out mouse input. Select another button to customize it.</div>
            ` : `
              <div class="cat-tabs">
                ${[
                  ['mouse', 'Mouse', '/asus/icn_mouse.svg'],
                  ['key', 'Key', '/asus/icn_key.svg'],
                  ['media', 'Media', '/asus/icn_media.svg'],
                  ['macro', 'Macro', '/asus/icn_macro.svg'],
                  ['disable', 'Disable', '/asus/icn_disable.svg'],
                ].map(([id, lbl, ico]) => `
                  <button class="cat-btn ${ui.mouseCat === id ? 'active' : ''}" data-mcat="${id}" type="button">
                    <img src="${ico}" alt="" /><span>${lbl}</span>
                  </button>`).join('')}
              </div>

              <div class="divider"></div>

              ${ui.mouseCat === 'macro' ? `
                <div class="col">
                  <div class="sec-label">Assign Saved Macro</div>
                  ${macros.length > 0 ? `
                    <select id="ms-macro-pick" class="select full">
                      ${macros.map(m => `<option value="${esc(m.id)}" ${m.id === ui.mouseMacroId ? 'selected' : ''}>${esc(m.name)} (${plural(m.steps.length, 'event')})</option>`).join('')}
                    </select>
                    <button id="ms-apply-macro" class="btn primary" type="button">Bind Macro to ${esc(selMeta.name)}</button>
                    <div class="muted" style="font-size:11px;">Uses guarded F14–F20 trigger with automatic read-back and undo backup.</div>
                  ` : '<div class="muted" style="font-size:12px;">No saved macros yet. Create one in the Macros workspace.</div>'}
                  <button id="ms-open-macros" class="btn" type="button">Open Macro Studio</button>
                </div>
              ` : `
                <div class="col">
                  <div class="sec-label">Assign Function</div>
                  <select id="ms-dst" class="select full">
                    ${(MOUSE_CAT_ACTIONS[ui.mouseCat] || MOUSE_CAT_ACTIONS.mouse).map(([code, lbl]) => `<option value="${code}" ${code === ui.mouseDest ? 'selected' : ''}>${esc(lbl)}</option>`).join('')}
                  </select>
                  ${ui.mouseCat === 'key' ? `<button id="ms-cap-key" class="btn ${ui.captureMode === 'mouse-key' ? 'recording' : ''}" type="button">${ui.captureMode === 'mouse-key' ? 'Press any key…' : 'Capture Key Press'}</button>` : ''}
                  <button id="ms-apply" class="btn primary" type="button">Apply Button Mapping</button>
                </div>
              `}
            `}

            ${snap && snap.restore_available ? `
              <div class="divider"></div>
              <button id="ms-restore" class="btn" type="button">Restore Previous Mapping</button>` : ''}
          </aside>
        </div>
      `;

      body.querySelectorAll('[data-mview]').forEach(b => b.onclick = () => {
        ui.mouseView = b.dataset.mview;
        const viewSlotsNow = MOUSE_SLOTS.filter(s => s.view === ui.mouseView);
        const pick = viewSlotsNow.find(s => s.slot !== 0) || viewSlotsNow[0];
        if (pick) ui.mouseSlot = pick.slot;
        render();
      });
      body.querySelectorAll('[data-mslot]').forEach(el => {
        el.onmouseenter = () => {
          const target = body.querySelector(`.g-btn[data-mslot="${el.dataset.mslot}"]`);
          if (target) target.classList.add('is-hover');
        };
        el.onmouseleave = () => {
          const target = body.querySelector(`.g-btn[data-mslot="${el.dataset.mslot}"]`);
          if (target) target.classList.remove('is-hover');
        };
        el.onclick = () => {
          ui.mouseSlot = parseInt(el.dataset.mslot, 10);
          const cur = bindings[ui.mouseSlot] ?? 0;
          if (state.mouse_macro_binds && state.mouse_macro_binds[String(ui.mouseSlot)]) {
            ui.mouseCat = 'macro';
            ui.mouseMacroId = state.mouse_macro_binds[String(ui.mouseSlot)];
          } else {
            ui.mouseDest = cur;
            for (const [cat, list] of Object.entries(MOUSE_CAT_ACTIONS)) {
              if (list.some(x => x[0] === cur)) { ui.mouseCat = cat; break; }
            }
          }
          render();
        };
      });
      body.querySelectorAll('[data-mcat]').forEach(b => b.onclick = () => {
        ui.captureMode = null;
        ui.mouseCat = b.dataset.mcat;
        const list = MOUSE_CAT_ACTIONS[ui.mouseCat];
        if (list && list.length > 0 && !list.some(x => x[0] === ui.mouseDest)) ui.mouseDest = list[0][0];
        render();
      });
      const dstSel = document.getElementById('ms-dst');
      if (dstSel) dstSel.onchange = () => ui.mouseDest = parseInt(dstSel.value, 10);
      const capK = document.getElementById('ms-cap-key');
      if (capK) capK.onclick = () => { ui.captureMode = ui.captureMode === 'mouse-key' ? null : 'mouse-key'; render(); };
      const appBtn = document.getElementById('ms-apply');
      if (appBtn) appBtn.onclick = () => ipc('mouseBinding', { id: dev.id, slot: ui.mouseSlot, destination: ui.mouseDest });
      const mp = document.getElementById('ms-macro-pick');
      if (mp) mp.onchange = () => ui.mouseMacroId = mp.value;
      const am = document.getElementById('ms-apply-macro');
      if (am) am.onclick = () => ipc('bindMouseMacro', { id: dev.id, slot: ui.mouseSlot, macroId: ui.mouseMacroId });
      const om = document.getElementById('ms-open-macros');
      if (om) om.onclick = () => { ui.nav = 'macros'; render(); };
      const rest = document.getElementById('ms-restore');
      if (rest) rest.onclick = () => ipc('mouseRestorePrevious', { id: dev.id });

    } else if (ui.mouseSubtab === 'performance') {
      const dpiArr = (snap && snap.dpi) || [400, 800, 1600, 3200];
      const activeStage = (snap && snap.dpi_stage) || ui.mouseDpiStage;
      const curDpi = dpiArr[ui.mouseDpiStage - 1] || 800;
      const poll = snap && snap.polling != null ? snap.polling : 3;
      const deb = snap && snap.debounce != null ? snap.debounce : 2;
      const ang = snap && snap.angle != null ? snap.angle : false;
      const lift = snap && snap.lift_off != null ? snap.lift_off : 0;

      body.innerHTML = `
        <div class="split-body">
          <div class="studio-col">
            <div class="studio-bar">
              <span class="sec-title">DPI Stages</span>
              <span class="tag accent">Active: Stage ${activeStage}</span>
            </div>

            <div class="studio-stage" style="justify-content:flex-start;padding:22px 24px;">
              <div class="dpi-grid">
                ${[1, 2, 3, 4].map(st => {
                  const v = dpiArr[st - 1] || 800;
                  const colors = ['#38bdf8', '#22c55e', '#f59e0b', '#e6002e'];
                  return `<button class="dpi-card ${ui.mouseDpiStage === st ? 'active' : ''}" data-dpi-st="${st}" type="button">
                    <div class="rt-k">Stage ${st}</div>
                    <div class="dpi-val">${v}</div>
                    <div class="dpi-bar"><div class="dpi-fill" style="width:${Math.min(100, Math.round((v / 26000) * 100))}%;background:${colors[st - 1]};"></div></div>
                  </button>`;
                }).join('')}
              </div>

              <div class="row" style="margin-bottom:20px;padding:12px 15px;background:var(--surface);border:1px solid var(--seam);border-radius:var(--radius-lg);">
                <input id="dpi-sl" type="range" min="100" max="26000" step="50" value="${curDpi}" style="flex:1;" />
                <span id="dpi-val" class="mono" style="min-width:74px;text-align:right;font-size:13px;font-weight:600;">${curDpi} DPI</span>
                <button id="dpi-apply" class="btn primary sm" type="button">Save Stage ${ui.mouseDpiStage}</button>
                <button id="dpi-activate" class="btn sm" type="button">Set Active</button>
              </div>

              <div class="field">
                <div>
                  <div class="field-label">Polling Rate</div>
                  <div class="field-sub">USB / 2.4 GHz wireless report interval</div>
                </div>
                <div class="seg">
                  ${[['125 Hz', 0], ['250 Hz', 1], ['500 Hz', 2], ['1000 Hz', 3]].map(([lbl, v]) => `<button class="seg-btn ${poll === v ? 'active' : ''}" data-poll="${v}" type="button">${lbl}</button>`).join('')}
                </div>
              </div>
              <div class="field">
                <div>
                  <div class="field-label">Button Debounce</div>
                  <div class="field-sub">Click response filter (lower is faster)</div>
                </div>
                <div class="seg">
                  ${[2, 3, 4, 5, 6, 7].map(v => `<button class="seg-btn ${deb === v ? 'active' : ''}" data-deb="${v}" type="button">${(v + 1) * 4} ms</button>`).join('')}
                </div>
              </div>
            </div>
          </div>

          <aside class="inspector-pane">
            <div>
              <div class="sec-label">Optical Sensor Tuning</div>
              <strong style="font-size:14px;">Tracking & Calibration</strong>
            </div>

            <div class="field">
              <div>
                <div class="field-label">Angle Snapping</div>
                <div class="field-sub">Linearize horizontal cursor drift</div>
              </div>
              <label class="switch"><input id="ms-angle" type="checkbox" ${ang ? 'checked' : ''} /><span class="switch-track"></span></label>
            </div>

            <div class="col" style="gap:8px;padding:10px 0;border-bottom:1px solid var(--seam);">
              <div class="row-between">
                <span class="field-label">Lift-Off Distance</span>
                <label class="switch" style="font-size:11px;"><input id="lift-confirm" type="checkbox" ${ui.mouseLiftConfirm ? 'checked' : ''} /><span class="switch-track"></span><span>Confirm</span></label>
              </div>
              <div class="field-sub">Changing lift-off resets surface calibration</div>
              <div class="row" style="gap:6px;margin-top:2px;">
                <button class="btn sm ${lift === 0 ? 'primary' : ''}" style="flex:1;" data-lift="0" ${!ui.mouseLiftConfirm ? 'disabled' : ''} type="button">Low</button>
                <button class="btn sm ${lift === 1 ? 'primary' : ''}" style="flex:1;" data-lift="1" ${!ui.mouseLiftConfirm ? 'disabled' : ''} type="button">High</button>
              </div>
            </div>

            <div class="h3-specs" style="margin-top:auto;">
              <div class="h3-spec-item"><div class="h3-spec-k">Sensor</div><div class="h3-spec-v">ROG 19K Optical</div></div>
              <div class="h3-spec-item"><div class="h3-spec-k">Report Rate</div><div class="h3-spec-v">${[125, 250, 500, 1000][poll] || 1000} Hz</div></div>
              <div class="h3-spec-item"><div class="h3-spec-k">Debounce</div><div class="h3-spec-v">${(deb + 1) * 4} ms</div></div>
              <div class="h3-spec-item"><div class="h3-spec-k">Onboard</div><div class="h3-spec-v">Profile ${activeProf + 1}</div></div>
            </div>
          </aside>
        </div>
      `;
      body.querySelectorAll('[data-dpi-st]').forEach(b => b.onclick = () => { ui.mouseDpiStage = parseInt(b.dataset.dpiSt, 10); render(); });
      const dsl = document.getElementById('dpi-sl');
      dsl.oninput = () => document.getElementById('dpi-val').textContent = `${dsl.value} DPI`;
      document.getElementById('dpi-apply').onclick = () => ipc('mouseDpi', { id: dev.id, stage: ui.mouseDpiStage, value: parseInt(dsl.value, 10) });
      document.getElementById('dpi-activate').onclick = () => ipc('mouseDpiStage', { id: dev.id, stage: ui.mouseDpiStage });
      body.querySelectorAll('[data-poll]').forEach(b => b.onclick = () => ipc('mousePolling', { id: dev.id, polling: parseInt(b.dataset.poll, 10) }));
      body.querySelectorAll('[data-deb]').forEach(b => b.onclick = () => ipc('mouseDebounce', { id: dev.id, debounce: parseInt(b.dataset.deb, 10) }));
      document.getElementById('ms-angle').onchange = e => ipc('mouseAngle', { id: dev.id, angle: e.target.checked });
      document.getElementById('lift-confirm').onchange = e => { ui.mouseLiftConfirm = e.target.checked; render(); };
      body.querySelectorAll('[data-lift]').forEach(b => b.onclick = () => ipc('mouseLiftOff', { id: dev.id, high: b.dataset.lift === '1', confirmed: ui.mouseLiftConfirm }));

    } else if (ui.mouseSubtab === 'lighting') {
      const nl = ui.mouseNative;
      const mMeta = MOUSE_NATIVE_MODES.find(m => m.id === nl.mode) || MOUSE_NATIVE_MODES[0];
      const zName = ({ 3: 'All Zones', 0: 'Logo', 1: 'Scroll Wheel', 2: 'Underglow' })[nl.zone] || 'All Zones';
      const fxPreview = nl.mode === 1 ? 'fx-breathing' : nl.mode === 2 ? 'fx-spectrum' : nl.mode === 3 ? 'fx-wave' : nl.mode === 5 ? 'fx-comet' : 'fx-static';
      const lvl = clamp((nl.brightness ?? 100) / 100, 0, 1);
      body.innerHTML = `
        <div class="split-body">
          <div class="preview-hero">
            <img class="dev-brand-corner" src="/asus/logo_rog.png" alt="" style="top:18px;left:22px;height:14px;" />
            ${renderDeviceVisual(dev, nl.colors[0], fxPreview, lvl)}
            <div class="preview-caption">
              <span>ZONE: <strong>${esc(zName.toUpperCase())}</strong></span>
              <span>MODE: <strong>${esc(mMeta.name.toUpperCase())}</strong></span>
              <span>COLOR: <strong id="ms-nat-cap-hex">${hexStr(nl.colors[0])}</strong></span>
              <span>BRIGHTNESS: <strong id="ms-nat-cap-br">${nl.brightness}%</strong></span>
            </div>
          </div>

          <aside class="inspector-pane">
            <div class="row-between">
              <div>
                <div class="sec-label" style="margin-bottom:2px;">Onboard Flash</div>
                <div class="obj-title">Mouse Lighting</div>
              </div>
              <button id="ms-nat-apply" class="btn primary sm" type="button">Apply</button>
            </div>

            <div>
              <div class="sec-label">Target Zone</div>
              <div class="seg" style="width:100%;">
                ${[['All', 3], ['Logo', 0], ['Wheel', 1], ['Under', 2]].map(([lbl, z]) => `<button class="seg-btn ${nl.zone === z ? 'active' : ''}" style="flex:1;justify-content:center;" data-mz="${z}" type="button">${lbl}</button>`).join('')}
              </div>
            </div>

            <div>
              <div class="sec-label">Effect Mode</div>
              <div class="fx-grid">
                ${MOUSE_NATIVE_MODES.map((m, idx) => `
                  <button class="fx-btn ${nl.mode === m.id ? 'active' : ''} ${MOUSE_NATIVE_MODES.length % 2 === 1 && idx === MOUSE_NATIVE_MODES.length - 1 ? 'span-full' : ''}" data-mmode="${m.id}" type="button">
                    <img src="${m.icon}" alt="" /><span>${esc(m.name)}</span>
                  </button>`).join('')}
              </div>
            </div>

            <div class="divider"></div>
            <div>
              <div class="sec-label">Color</div>
              ${renderColorBlock('ms-nat', nl.colors[0], true)}
            </div>

            <div class="divider"></div>
            <div>
              <div class="row-between" style="margin-bottom:4px;">
                <span class="sec-label" style="margin:0;">Brightness</span>
                <span id="ms-nat-br-val" class="mono muted" style="font-size:11.5px;">${nl.brightness}%</span>
              </div>
              <input id="ms-nat-br" type="range" min="0" max="100" step="5" value="${nl.brightness}" aria-label="Mouse onboard brightness" />
            </div>
          </aside>
        </div>
      `;
      const previewMsNat = (col, bri) => {
        const l = clamp(bri / 100, 0, 1).toFixed(2);
        body.querySelectorAll('.preview-hero .hw-led, .preview-hero .hw-led-bloom').forEach(el => {
          el.style.setProperty('--led-col', rgbStr(col));
          el.style.setProperty('--led-lvl', l);
        });
        const hx = document.getElementById('ms-nat-cap-hex');
        if (hx) hx.textContent = hexStr(col);
        const brCap = document.getElementById('ms-nat-cap-br');
        if (brCap) brCap.textContent = `${bri}%`;
        const brVal = document.getElementById('ms-nat-br-val');
        if (brVal) brVal.textContent = `${bri}%`;
      };
      body.querySelectorAll('[data-mz]').forEach(b => b.onclick = () => { nl.zone = parseInt(b.dataset.mz, 10); render(); });
      body.querySelectorAll('[data-mmode]').forEach(b => b.onclick = () => {
        nl.mode = parseInt(b.dataset.mmode, 10);
        if (![0, 1, 2, 4].includes(nl.mode)) nl.zone = 3;
        render();
      });
      bindColorBlock(body, 'ms-nat', nl.colors[0], c => { nl.colors[0] = c; render(); }, c => previewMsNat(c, nl.brightness));
      const msNatBr = document.getElementById('ms-nat-br');
      msNatBr.oninput = e => previewMsNat(nl.colors[0], parseInt(e.target.value, 10));
      msNatBr.onchange = e => { nl.brightness = parseInt(e.target.value, 10); render(); };
      document.getElementById('ms-nat-apply').onclick = () => ipc('peripheralLighting', { id: dev.id, lighting: nl });

    } else {
      const sleep = snap && snap.sleep != null ? snap.sleep : 3;
      const warn = snap && snap.warning != null ? snap.warning : 20;
      const pct = snap && snap.battery != null ? snap.battery : 0;
      const hasBat = snap && snap.battery != null;
      const circ = 2 * Math.PI * 42;
      const sleepLbl = ({ 0: '1 min', 1: '2 min', 2: '3 min', 3: '5 min', 4: '10 min', 255: 'Never' })[sleep] || '5 min';
      body.innerHTML = `
        <div class="split-body">
          <div class="preview-hero">
            <img class="dev-brand-corner" src="/asus/logo_rog.png" alt="" style="top:18px;left:22px;height:14px;" />
            <div class="row" style="gap:40px;align-items:center;">
              <img src="/asus/gladius_base.png" alt="ROG Gladius III Wireless" style="height:240px;width:auto;object-fit:contain;filter:drop-shadow(0 18px 26px rgba(0,0,0,0.75));" />
              <div class="col" style="gap:16px;align-items:flex-start;">
                <div class="ring-gauge">
                  <svg viewBox="0 0 100 100">
                    <circle cx="50" cy="50" r="42" fill="none" stroke="var(--surface-2)" stroke-width="7"/>
                    <circle id="bat-ring-arc" cx="50" cy="50" r="42" fill="none" stroke="${!hasBat ? 'var(--seam-hi)' : pct > 25 ? 'var(--ok)' : 'var(--bad)'}" stroke-width="7" stroke-linecap="round" stroke-dasharray="${circ}" stroke-dashoffset="${circ * (1 - (hasBat ? pct : 0) / 100)}"/>
                  </svg>
                  <div class="ring-label">
                    <div id="bat-ring-pct" class="ring-pct">${hasBat ? pct + '%' : '—'}</div>
                    <div id="bat-ring-state" class="muted" style="font-size:10.5px;">${snap && snap.charging ? 'Charging' : 'Battery'}</div>
                  </div>
                </div>
                <div class="h3-specs" style="min-width:240px;">
                  <div class="h3-spec-item"><div class="h3-spec-k">Idle Sleep</div><div class="h3-spec-v">${sleepLbl}</div></div>
                  <div class="h3-spec-item"><div class="h3-spec-k">Low Alert</div><div class="h3-spec-v">${warn === 0 ? 'Off' : warn + '%'}</div></div>
                </div>
              </div>
            </div>
          </div>

          <aside class="inspector-pane">
            <div>
              <div class="sec-label">Wireless Power</div>
              <strong style="font-size:14px;">Power Management</strong>
              <div class="muted" style="font-size:11.5px;margin-top:4px;">Click Read Device in the header to query live battery and sleep timers.</div>
            </div>
            <div class="divider"></div>
            <div class="field">
              <span class="field-label">Sleep after idle</span>
              <select id="ms-sleep" class="select">
                ${[[0, '1 min'], [1, '2 min'], [2, '3 min'], [3, '5 min'], [4, '10 min'], [255, 'Never']].map(([v, l]) => `<option value="${v}" ${sleep === v ? 'selected' : ''}>${l}</option>`).join('')}
              </select>
            </div>
            <div class="field">
              <span class="field-label">Low battery warning</span>
              <select id="ms-warn" class="select">
                ${[0, 10, 15, 20, 25, 30, 50].map(v => `<option value="${v}" ${warn === v ? 'selected' : ''}>${v === 0 ? 'Off' : v + '%'}</option>`).join('')}
              </select>
            </div>
            <button id="ms-pwr-apply" class="btn primary" type="button">Save Power Settings</button>
          </aside>
        </div>
      `;
      document.getElementById('ms-pwr-apply').onclick = () => ipc('mousePower', {
        id: dev.id,
        sleep: parseInt(document.getElementById('ms-sleep').value, 10),
        warning: parseInt(document.getElementById('ms-warn').value, 10),
      });
    }
  }

  function renderGladiusLeaders(view, activeSlot) {
    const lines = view === 'side'
      ? [
          { slot: 3, pts: '175,184 260,184 312,196', dot: [312, 196] },
          { slot: 4, pts: '415,184 345,184 312,150', dot: [312, 150] },
        ]
      : [
          { slot: 0, pts: '170,120 226,120 264,98', dot: [264, 98] },
          { slot: 6, pts: '170,184 234,184 290,78', dot: [290, 78] },
          { slot: 2, pts: '170,248 238,248 290,98', dot: [290, 98] },
          { slot: 7, pts: '420,120 356,120 302,114', dot: [302, 114] },
          { slot: 5, pts: '420,184 352,184 298,136', dot: [298, 136] },
          { slot: 1, pts: '420,248 360,248 326,100', dot: [326, 100] },
        ];
    return `
      <svg class="mouse-leaders" viewBox="0 0 590 368" preserveAspectRatio="none" aria-hidden="true">
        ${lines.map(l => `
          <polyline class="${activeSlot === l.slot ? 'active' : ''}" points="${l.pts}" />
          <circle class="${activeSlot === l.slot ? 'active' : ''}" cx="${l.dot[0]}" cy="${l.dot[1]}" r="${activeSlot === l.slot ? 3.5 : 2.2}" />
        `).join('')}
      </svg>`;
  }

  function renderGladiusStage(view, activeSlot) {
    const baseImg = view === 'side' ? '/asus/gladius_side.svg' : '/asus/gladius_top.svg';
    const overlays = view === 'side'
      ? [
          { slot: 4, cls: 'b9', label: 'Side Forward' },
          { slot: 3, cls: 'b8', label: 'Side Back' },
        ]
      : [
          { slot: 0, cls: 'b1', label: 'Left Click' },
          { slot: 1, cls: 'b2', label: 'Right Click' },
          { slot: 6, cls: 'b4', label: 'Scroll Up' },
          { slot: 2, cls: 'b3', label: 'Wheel Click' },
          { slot: 7, cls: 'b5', label: 'Scroll Down' },
          { slot: 5, cls: 'b6', label: 'DPI Button' },
        ];
    return `
      <div class="gladius-stage" aria-label="ROG Gladius III Wireless ${view === 'side' ? 'left side' : 'top'} diagram">
        ${view === 'top' ? '<img class="gladius-photo-underlay" src="/asus/gladius_base.png" alt="" />' : ''}
        <div class="gladius-base" style="background-image:url('${baseImg}');"></div>
        ${overlays.map(o => `<button class="g-btn ${o.cls} ${activeSlot === o.slot ? 'active' : ''}" data-mslot="${o.slot}" type="button" title="${esc(o.label)}" aria-label="${esc(o.label)}"></button>`).join('')}
      </div>`;
  }

  /* ---------- View 5: Studio TUF Gaming H3 Wireless (Battery Only, No EQ) ---------- */
  function renderHeadset(ws, dev) {
    const snap = (state.snapshots && state.snapshots[dev.id]) || null;
    const bat = snap && snap.battery != null ? snap.battery : 0;
    const hasBat = snap && snap.battery != null;
    const circ = 2 * Math.PI * 42;

    ws.innerHTML = `
      <header class="ws-header">
        <div class="ws-title-group">
          ${renderBrandBadge(dev.brand, false)}
          <h1 class="ws-title">${esc(dev.name)}</h1>
          <span class="tag tuf">2.4 GHz</span>
        </div>
        <div class="ws-actions">
          <button id="h3-read" class="btn primary sm" type="button">Read Battery</button>
        </div>
      </header>

      <div class="h3-showcase">
        <div class="h3-stage">
          ${renderBrandBadge(dev.brand, true)}
          <img class="h3-photo" src="/asus/tuf_h3_card.png" alt="${esc(dev.name)}" />
        </div>
        <div class="h3-info">
          <div class="row" style="gap:24px;align-items:center;">
            <div class="ring-gauge">
              <svg viewBox="0 0 100 100">
                <circle cx="50" cy="50" r="42" fill="none" stroke="var(--surface-2)" stroke-width="7"/>
                <circle id="bat-ring-arc" cx="50" cy="50" r="42" fill="none" stroke="var(--tuf)" stroke-width="7" stroke-linecap="round" stroke-dasharray="${circ}" stroke-dashoffset="${circ * (1 - (hasBat ? bat : 0) / 100)}"/>
              </svg>
              <div class="ring-label">
                <div id="bat-ring-pct" class="ring-pct">${hasBat ? bat + '%' : '—'}</div>
                <div id="bat-ring-state" class="muted" style="font-size:10.5px;">${snap && snap.charging ? 'Charging' : 'Battery'}</div>
              </div>
            </div>
            <div class="col" style="flex:1;gap:6px;">
              <div class="sec-label" style="margin:0;">Telemetry</div>
              <div class="row" style="gap:8px;">
                <img src="/asus/icn_headset.svg" alt="" style="width:18px;height:18px;filter:var(--ico-filter);" />
                <strong style="font-size:17px;">Wireless Status</strong>
              </div>
              <div class="muted" style="font-size:12.5px;">${snap && snap.notes && snap.notes.length ? esc(snap.notes[0]) : 'Click Read Battery to query the 2.4 GHz USB receiver.'}</div>
            </div>
          </div>

          <div class="h3-specs">
            <div class="h3-spec-item">
              <div class="h3-spec-k">Audio Driver</div>
              <div class="h3-spec-v">Native Windows USB Audio</div>
            </div>
            <div class="h3-spec-item">
              <div class="h3-spec-k">Background Agents</div>
              <div class="h3-spec-v" style="color:var(--ok);">None (Zero APO / EQ)</div>
            </div>
            <div class="h3-spec-item">
              <div class="h3-spec-k">Receiver Link</div>
              <div class="h3-spec-v">2.4 GHz USB-C Dongle</div>
            </div>
            <div class="h3-spec-item">
              <div class="h3-spec-k">Telemetry</div>
              <div class="h3-spec-v">On-demand HID Query</div>
            </div>
          </div>

          <div class="muted" style="font-size:11.5px;border-top:1px solid var(--seam);padding-top:14px;">
            Battery and wireless link status only. Audio processing stays strictly on Windows native USB drivers with zero ASUS audio APOs or background agents.
          </div>
        </div>
      </div>
    `;
    document.getElementById('h3-read').onclick = () => ipc('peripheralInspect', { id: dev.id });
  }

  /* ---------- View 5b: Universal Peripheral Studio (Any Discovered or Wired Device) ---------- */
  function renderGenericDevice(ws, dev) {
    const prof = activeProfile();
    const ds = deviceSettings(dev.id);
    const l = lightingForDevice(dev);
    const isOff = !state.lights_enabled || l.effect === 'Off';
    const col = isOff ? [0, 0, 0] : (l.color || [230, 0, 46]);
    const fxCls = isOff ? 'fx-off' : fxClassFor(l.effect);
    const devBri = clamp((prof.brightness ?? 1) * (ds.brightness ?? 1), 0, 1);
    const isSpec = l.effect === 'Wave' || l.effect === 'Spectrum' || l.effect === 'Fade';
    const ledLvl = isOff ? 0 : (isSpec ? 1 : Math.min(1, Math.max(col[0], col[1], col[2]) / 255)) * devBri;
    const fxMeta = EFFECTS.find(f => f.id === l.effect) || EFFECTS[0];
    const snap = (state.snapshots && state.snapshots[dev.id]) || null;
    const hasBat = !!(dev.capabilities && dev.capabilities.battery);
    const hasSegs = (dev.led_count || 0) > 1;
    if (ui.gdPaintDevId !== dev.id) {
      ui.gdPaintDevId = dev.id;
      ui.gdPaintColor = null;
    }

    const segCount = hasSegs ? Math.min(dev.led_count, 24) : 0;
    const ledColors = hasSegs
      ? (Array.isArray(ds.leds) && ds.leds.length === dev.led_count
        ? ds.leds.map(c => [c[0], c[1], c[2]])
        : Array.from({ length: dev.led_count }, () => [col[0], col[1], col[2]]))
      : [];

    const previewHeroHtml = `
      <div class="preview-hero">
        ${renderBrandBadge(dev.brand, true)}
        ${renderDeviceVisual(dev, col, fxCls, ledLvl)}
        <div class="preview-caption">
          <span>BUS: <strong>${esc((dev.transport || 'Custom').toUpperCase())}</strong></span>
          <span>LEDS: <strong>${dev.led_count || 0}</strong></span>
          <span>EFFECT: <strong>${esc(l.effect.toUpperCase())}</strong></span>
          <span>COLOR: <strong id="gd-cap-hex">${hexStr(col)}</strong></span>
        </div>
      </div>`;

    const segDockHtml = hasSegs ? `
      <div class="seg-painter-dock">
        <div class="row-between" style="margin-bottom:8px;">
          <span class="sec-label" style="margin:0;">Segments</span>
          <div class="row" style="gap:6px;">
            <button id="gd-seg-fill" class="btn sm ghost" type="button">Fill</button>
            <button id="gd-seg-sync" class="btn sm ghost" type="button">Sync</button>
          </div>
        </div>
        <div class="seg-strip" id="gd-seg-strip">
          ${Array.from({ length: segCount }, (_, s) => {
            const lo = Math.floor((s * dev.led_count) / segCount);
            const hi = Math.floor(((s + 1) * dev.led_count) / segCount);
            const sc = ledColors[lo] || col;
            const title = hi - lo > 1 ? `LED ${lo + 1}-${hi}` : `LED ${lo + 1}`;
            return `<button class="seg-cell" data-seg="${s}" style="--scol:${rgbStr(sc)};" title="${title}" aria-label="${title}" type="button"></button>`;
          }).join('')}
        </div>
      </div>` : '';

    ws.innerHTML = `
      <header class="ws-header">
        <div class="ws-title-group">
          ${renderBrandBadge(dev.brand, false)}
          <h1 class="ws-title">${esc(dev.name)}</h1>
          <span class="tag">${esc(dev.transport || dev.kind)}</span>
        </div>
        <div class="ws-actions">
          ${hasBat ? `<span id="gd-bat-tag" class="tag">${snap && snap.battery != null ? `${snap.battery}%` : '—'}</span><button id="gd-read-bat" class="btn sm ghost" type="button">Read</button>` : ''}
          ${dev.led_count > 0 ? '<button id="gd-identify" class="btn sm" type="button">Identify</button>' : ''}
          <button id="gd-sync" class="sync-pill ${ds.synced ? 'on' : ''}" type="button">${ds.synced ? 'Synced' : 'Custom'}</button>
        </div>
      </header>

      <div class="split-body">
        ${hasSegs ? `<div class="studio-col">${previewHeroHtml}${segDockHtml}</div>` : previewHeroHtml}

        <aside class="inspector-pane">
          <div>
            <div class="sec-label">Lighting</div>
            <div class="fx-grid">
              ${EFFECTS.map(fx => `
                <button class="fx-btn ${l.effect === fx.id ? 'active' : ''}" data-gdfx="${fx.id}" type="button">
                  <img src="${fx.icon}" alt="" /><span>${esc(fx.name)}</span>
                </button>`).join('')}
            </div>
          </div>

          ${fxMeta.hasColor ? `
            <div class="divider"></div>
            <div>
              <div class="sec-label">Color</div>
              ${renderColorBlock('gd-col', col, true)}
            </div>` : ''}

          <div class="divider"></div>
          ${renderDeviceTrim(dev)}

          <div class="divider"></div>
          <div class="col" style="gap:8px;">
            <div class="sec-label" style="margin:0;">Display</div>
            <div class="wire-field">
              <label>Name</label>
              <input id="gd-name" class="input sm full" value="${esc(dev.name)}" />
            </div>
            <div class="wire-grid-2">
              <div class="wire-field">
                <label>Brand</label>
                <input id="gd-brand" class="input sm full" list="brand-list" value="${esc(dev.brand || '')}" />
              </div>
              <div class="wire-field">
                <label>Visual</label>
                <select id="gd-visual" class="select sm full">
                  ${VISUAL_OPTIONS.map(([v, lbl]) => `<option value="${v}" ${(dev.visual || 'auto') === v ? 'selected' : ''}>${esc(lbl)}</option>`).join('')}
                </select>
              </div>
            </div>
            <div class="photo-row">
              <span class="field-label">Photo</span>
              <div class="row" style="gap:6px;">
                <button id="gd-photo-up" class="btn sm" type="button">Upload</button>
                ${dev.image ? '<button id="gd-photo-clr" class="btn sm ghost" type="button">Clear</button>' : ''}
              </div>
            </div>
            <div class="row" style="gap:6px;margin-top:2px;">
              <button id="gd-save-disp" class="btn sm primary" style="flex:1;" type="button">Save</button>
              ${dev.capabilities && dev.capabilities.custom_wired ? '<button id="gd-remove" class="btn sm danger" type="button">Remove</button>' : ''}
            </div>
          </div>
          <datalist id="brand-list">${BRAND_PRESETS.map(b => `<option value="${esc(b)}">`).join('')}</datalist>
        </aside>
      </div>
    `;

    const batRead = document.getElementById('gd-read-bat');
    if (batRead) batRead.onclick = () => ipc('peripheralInspect', { id: dev.id });
    const idBtn = document.getElementById('gd-identify');
    if (idBtn) idBtn.onclick = () => ipc('identifyDevice', { id: dev.id });
    document.getElementById('gd-sync').onclick = () => ipc('setDeviceSynced', { id: dev.id, synced: !ds.synced });

    const sendGd = (eff, c, spd) => ipc('setLighting', { target: dev.id, effect: eff, r: c[0], g: c[1], b: c[2], speed: spd });
    ws.querySelectorAll('[data-gdfx]').forEach(b => b.onclick = () => sendGd(b.dataset.gdfx, col, l.speed ?? 2));
    bindColorBlock(
      ws,
      'gd-col',
      col,
      c => {
        ui.gdPaintColor = [...c];
        sendGd(l.effect === 'Off' ? 'Static' : l.effect, c, l.speed ?? 2);
      },
      c => {
        ui.gdPaintColor = [...c];
        ws.querySelectorAll('.preview-hero .hw-led, .preview-hero .hw-led-bloom, .preview-hero .hw-svg-glow, .preview-hero .hw-minimal-fill, .preview-hero .hw-photo-accent').forEach(el => {
          el.style.setProperty('--led-col', rgbStr(c));
        });
        const hx = document.getElementById('gd-cap-hex');
        if (hx) hx.textContent = hexStr(c);
      },
    );

    if (hasSegs) {
      const strip = document.getElementById('gd-seg-strip');
      let segDirty = false;
      const paintSegment = (s, cell) => {
        if (Number.isNaN(s) || s < 0 || s >= segCount) return;
        const brush = ui.gdPaintColor || col;
        const lo = Math.floor((s * dev.led_count) / segCount);
        const hi = Math.floor(((s + 1) * dev.led_count) / segCount);
        for (let i = lo; i < hi; i++) ledColors[i] = [brush[0], brush[1], brush[2]];
        if (cell) cell.style.setProperty('--scol', rgbStr(brush));
        segDirty = true;
      };
      if (strip) {
        strip.onpointerdown = e => {
          const cell = e.target.closest('.seg-cell');
          if (!cell) return;
          e.preventDefault();
          strip.setPointerCapture(e.pointerId);
          ui.draggingSeg = true;
          paintSegment(parseInt(cell.dataset.seg, 10), cell);
        };
        strip.onpointermove = e => {
          if (!ui.draggingSeg) return;
          const under = document.elementFromPoint(e.clientX, e.clientY);
          const cell = under && under.closest && under.closest('.seg-cell');
          if (cell && strip.contains(cell)) {
            paintSegment(parseInt(cell.dataset.seg, 10), cell);
          }
        };
        const finishPaint = () => {
          if (!ui.draggingSeg) return;
          ui.draggingSeg = false;
          if (segDirty) {
            segDirty = false;
            ipc('setDeviceLeds', { id: dev.id, leds: ledColors });
          }
        };
        strip.onpointerup = finishPaint;
        strip.onpointercancel = finishPaint;
      }
      const fillBtn = document.getElementById('gd-seg-fill');
      if (fillBtn) {
        fillBtn.onclick = () => {
          const brush = ui.gdPaintColor || col;
          for (let i = 0; i < dev.led_count; i++) ledColors[i] = [brush[0], brush[1], brush[2]];
          ws.querySelectorAll('#gd-seg-strip .seg-cell').forEach(el => el.style.setProperty('--scol', rgbStr(brush)));
          ipc('setDeviceLeds', { id: dev.id, leds: ledColors });
        };
      }
      const syncBtn = document.getElementById('gd-seg-sync');
      if (syncBtn) syncBtn.onclick = () => ipc('setDeviceLeds', { id: dev.id, leds: null });
    }

    const devBr = document.getElementById('dev-bright');
    if (devBr) {
      devBr.oninput = () => document.getElementById('dev-bright-val').textContent = `${devBr.value}%`;
      devBr.onchange = () => ipc('setDeviceBrightness', { id: dev.id, value: parseInt(devBr.value, 10) / 100 });
    }
    const devOrd = document.getElementById('dev-order');
    if (devOrd) devOrd.onchange = () => ipc('setDeviceColourOrder', { id: dev.id, order: devOrd.value });

    document.getElementById('gd-photo-up').onclick = () => pickAndUploadImage(dev.id);
    const gdPhotoClr = document.getElementById('gd-photo-clr');
    if (gdPhotoClr) gdPhotoClr.onclick = () => ipc('removeDeviceImage', { id: dev.id });

    document.getElementById('gd-save-disp').onclick = () => ipc('setDeviceOverride', {
      id: dev.id,
      name: document.getElementById('gd-name').value.trim(),
      brand: document.getElementById('gd-brand').value.trim(),
      visual: document.getElementById('gd-visual').value,
    });
    const rmBtn = document.getElementById('gd-remove');
    if (rmBtn) rmBtn.onclick = () => { ipc('removeCustomDevice', { id: dev.id }); ui.nav = 'devices'; render(); };
  }

  /* ---------- View 5c: Devices & Discovery Hub ---------- */
  function renderDevices(ws) {
    const devs = state.devices || [];
    const disc = (state.discovery && state.discovery.items) || [];
    const filtered = ui.devFilter === 'all' ? disc : disc.filter(it => it.bus === ui.devFilter);
    if (!ui.selectedDevMgr && devs.length > 0) ui.selectedDevMgr = devs[0].id;
    const selDev = devs.find(d => d.id === ui.selectedDevMgr) || devs[0] || null;

    ws.innerHTML = `
      <header class="ws-header">
        <div class="ws-title-group">
          <svg class="rail-svg" style="opacity:0.9;" viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/></svg>
          <h1 class="ws-title">Devices</h1>
          <span class="ws-meta">${plural(devs.length, 'device')}</span>
        </div>
        <div class="ws-actions">
          <button id="dev-import-btn" class="btn sm ghost" type="button">Import</button>
          <button id="dev-export-btn" class="btn sm ghost" type="button">Export</button>
          <button id="dev-scan-btn" class="btn sm primary" type="button" ${state.scanning ? 'disabled' : ''}>
            ${state.scanning ? '<span class="scan-spin"></span>Scanning' : 'Scan Buses'}
          </button>
          <button id="dev-rescan-btn" class="btn sm" type="button" ${state.scanning ? 'disabled' : ''}>Rescan</button>
        </div>
      </header>

      <nav class="subnav">
        <button class="subtab ${ui.devSubtab === 'connected' ? 'active' : ''}" data-dtab="connected" type="button">My Devices (${devs.length})</button>
        <button class="subtab ${ui.devSubtab === 'discover' ? 'active' : ''}" data-dtab="discover" type="button">Discover &amp; Wire (${disc.length})</button>
      </nav>

      <div id="dev-body" style="flex:1;min-height:0;display:flex;flex-direction:column;overflow:hidden;"></div>
      <datalist id="brand-list">${BRAND_PRESETS.map(b => `<option value="${esc(b)}">`).join('')}</datalist>
    `;

    document.getElementById('dev-import-btn').onclick = () => {
      const inp = document.createElement('input');
      inp.type = 'file';
      inp.accept = '.json,application/json';
      inp.onchange = () => {
        const file = inp.files && inp.files[0];
        if (!file) return;
        const reader = new FileReader();
        reader.onload = () => {
          if (typeof reader.result === 'string') {
            ipc('importCustomDevices', { json: reader.result });
          }
        };
        reader.readAsText(file);
      };
      inp.click();
    };
    document.getElementById('dev-export-btn').onclick = () => ipc('exportCustomDevices');
    document.getElementById('dev-scan-btn').onclick = () => {
      ui.devSubtab = 'discover';
      ipc('scanDevices');
      render();
    };
    document.getElementById('dev-rescan-btn').onclick = () => ipc('rescanHardware');
    ws.querySelectorAll('[data-dtab]').forEach(b => b.onclick = () => { ui.devSubtab = b.dataset.dtab; render(); });

    const body = document.getElementById('dev-body');
    if (ui.devSubtab === 'connected') {
      const prof = activeProfile();
      body.innerHTML = `
        <div class="split-body">
          <div class="canvas-pane">
            <div class="dev-grid">
              ${devs.map(d => {
                const l = lightingForDevice(d);
                const isOff = !state.lights_enabled || l.effect === 'Off' || d.led_count === 0;
                const col = isOff ? [0, 0, 0] : (l.color || [230, 0, 46]);
                const fxCls = isOff ? 'fx-off' : fxClassFor(l.effect);
                const compact = state.show_peripheral_visuals === false || d.visual === 'minimal';
                return `
                  <div class="dev-bay ${selDev && selDev.id === d.id ? 'selected' : ''} ${compact ? 'compact-bay' : ''}" data-mgr-dev="${esc(d.id)}" style="${d.hidden ? 'opacity:0.5;' : ''}">
                    <div class="dev-stage">
                      ${renderBrandBadge(d.brand, true)}
                      ${renderDeviceVisual(d, col, fxCls, isOff ? 0 : (prof.brightness ?? 1))}
                    </div>
                    <div class="dev-foot">
                      <div style="min-width:0;">
                        <div class="dev-name">${esc(d.name)}</div>
                        <div class="dev-sub">${esc(d.transport || d.kind)} · ${d.led_count ? plural(d.led_count, 'LED') : 'No LEDs'}${d.hidden ? ' · Hidden' : ''}</div>
                      </div>
                      <div class="dev-mgr-actions">
                        ${d.led_count > 0 ? `<button class="btn sm ghost" data-mgr-id="${esc(d.id)}" type="button">Identify</button>` : ''}
                      </div>
                    </div>
                  </div>`;
              }).join('')}
            </div>
          </div>

          <aside class="inspector-pane">
            ${selDev ? `
              <div>
                <div class="sec-label">Selected Device</div>
                <div class="row-between">
                  <div class="obj-title" style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${esc(selDev.name)}</div>
                  <span class="tag">${esc(selDev.transport || selDev.kind)}</span>
                </div>
              </div>

              <div class="divider"></div>

              <div class="wire-field">
                <label>Name</label>
                <input id="mgr-name" class="input sm full" value="${esc(selDev.name)}" />
              </div>

              <div class="wire-field">
                <label>Brand</label>
                <input id="mgr-brand" class="input sm full" list="brand-list" value="${esc(selDev.brand || '')}" />
              </div>

              <div class="wire-grid-2">
                <div class="wire-field">
                  <label>Category</label>
                  <select id="mgr-kind" class="select sm full">
                    ${KIND_OPTIONS.map(([k, lbl]) => `<option value="${k}" ${selDev.kind === k ? 'selected' : ''}>${esc(lbl)}</option>`).join('')}
                  </select>
                </div>
                <div class="wire-field">
                  <label>Visual</label>
                  <select id="mgr-visual" class="select sm full">
                    ${VISUAL_OPTIONS.map(([v, lbl]) => `<option value="${v}" ${(selDev.visual || 'auto') === v ? 'selected' : ''}>${esc(lbl)}</option>`).join('')}
                  </select>
                </div>
              </div>

              <div class="photo-row">
                <span class="field-label">Photo</span>
                <div class="row" style="gap:6px;">
                  <button id="mgr-photo-up" class="btn sm" type="button">Upload</button>
                  ${selDev.image ? '<button id="mgr-photo-clr" class="btn sm ghost" type="button">Clear</button>' : ''}
                </div>
              </div>

              <div class="field">
                <span class="field-label">Show in Lighting</span>
                <label class="switch"><input id="mgr-visible" type="checkbox" ${!selDev.hidden ? 'checked' : ''} /><span class="switch-track"></span></label>
              </div>

              <div class="row" style="gap:6px;">
                <button id="mgr-save" class="btn sm primary" style="flex:1;" type="button">Save</button>
                <button id="mgr-reset" class="btn sm" type="button">Reset</button>
              </div>

              ${selDev.led_count > 0 ? '<button id="mgr-blink" class="btn sm" type="button">Identify Pulse</button>' : ''}

              ${selDev.capabilities && selDev.capabilities.custom_wired ? `
                <div class="divider"></div>
                <button id="mgr-remove" class="btn sm danger" type="button">Remove Device</button>` : ''}

              <div class="divider" style="margin-top:auto;"></div>
              <div class="field" style="padding:4px 0;">
                <span class="field-label">Show Brands</span>
                <label class="switch"><input id="mgr-show-brands" type="checkbox" ${state.show_brands !== false ? 'checked' : ''} /><span class="switch-track"></span></label>
              </div>
              <div class="field" style="padding:4px 0;">
                <span class="field-label">Peripheral Visuals</span>
                <label class="switch"><input id="mgr-show-vis" type="checkbox" ${state.show_peripheral_visuals !== false ? 'checked' : ''} /><span class="switch-track"></span></label>
              </div>
            ` : `
              <div class="muted" style="padding:24px 0;text-align:center;">No devices wired</div>
            `}
          </aside>
        </div>
      `;

      body.querySelectorAll('[data-mgr-dev]').forEach(card => {
        card.onclick = e => {
          if (e.target.closest('[data-mgr-id]')) return;
          ui.selectedDevMgr = card.dataset.mgrDev;
          render();
        };
      });
      body.querySelectorAll('[data-mgr-id]').forEach(btn => {
        btn.onclick = e => { e.stopPropagation(); ipc('identifyDevice', { id: btn.dataset.mgrId }); };
      });
      if (selDev) {
        document.getElementById('mgr-photo-up').onclick = () => pickAndUploadImage(selDev.id);
        const mgrPhotoClr = document.getElementById('mgr-photo-clr');
        if (mgrPhotoClr) mgrPhotoClr.onclick = () => ipc('removeDeviceImage', { id: selDev.id });
        document.getElementById('mgr-save').onclick = () => ipc('setDeviceOverride', {
          id: selDev.id,
          name: document.getElementById('mgr-name').value.trim(),
          brand: document.getElementById('mgr-brand').value.trim(),
          kind: document.getElementById('mgr-kind').value,
          visual: document.getElementById('mgr-visual').value,
          hidden: !document.getElementById('mgr-visible').checked,
        });
        document.getElementById('mgr-reset').onclick = () => ipc('clearDeviceOverride', { id: selDev.id });
        const bl = document.getElementById('mgr-blink');
        if (bl) bl.onclick = () => ipc('identifyDevice', { id: selDev.id });
        const rm = document.getElementById('mgr-remove');
        if (rm) rm.onclick = () => { ui.selectedDevMgr = ''; ipc('removeCustomDevice', { id: selDev.id }); };
        document.getElementById('mgr-show-brands').onchange = e => ipc('setDisplayOptions', { show_brands: e.target.checked });
        document.getElementById('mgr-show-vis').onchange = e => ipc('setDisplayOptions', { show_peripheral_visuals: e.target.checked });
      }
    } else {
      const w = ui.wire;
      const presets = state.wiring_presets || [];
      body.innerHTML = `
        <div class="split-body">
          <div class="studio-col">
            <div class="discover-toolbar">
              <div class="seg" role="group" aria-label="Filter bus">
                ${[['all', 'All'], ['usb', 'USB'], ['ble', 'Bluetooth'], ['lan', 'Network'], ['serial', 'Serial']].map(([k, lbl]) =>
                  `<button class="seg-btn ${ui.devFilter === k ? 'active' : ''}" data-dflt="${k}" type="button">${lbl}</button>`
                ).join('')}
              </div>
              <span class="mono muted" style="font-size:11px;">${plural(filtered.length, 'device')}</span>
            </div>

            <div class="canvas-pane">
              <div class="discover-list">
                ${filtered.map((item, idx) => `
                  <div class="discover-row ${ui.selectedDiscIdx === idx ? 'selected' : ''}" data-disc-idx="${idx}">
                    <div class="discover-row-main">
                      <div class="discover-ico">${kindIconSvg(item.kind)}</div>
                      <div style="min-width:0;">
                        <div class="discover-name">${esc(item.name)}</div>
                        <div class="discover-sub">
                          ${renderBrandBadge(item.brand, false)}
                          <span>${esc(item.protocol)}</span>
                          <span>·</span>
                          <span>${esc(item.detail)}</span>
                        </div>
                      </div>
                    </div>
                    <div class="discover-right">
                      <span class="tag ${item.status === 'wired' ? 'ok' : item.status === 'ready' ? 'accent' : ''}">${esc(item.status)}</span>
                      <button class="btn sm ${item.status === 'wired' ? 'ghost' : ''}" data-disc-pick="${idx}" type="button">${item.status === 'wired' ? 'Edit' : 'Wire'}</button>
                    </div>
                  </div>`).join('') || `
                  <div class="muted" style="padding:48px 24px;text-align:center;">
                    <div style="font-weight:600;color:var(--ink-2);margin-bottom:8px;">No Devices Scanned</div>
                    <button id="disc-empty-scan" class="btn sm primary" type="button">Scan Buses</button>
                  </div>`}
              </div>
            </div>
          </div>

          <aside class="inspector-pane">
            <div class="row-between">
              <div>
                <div class="sec-label" style="margin-bottom:2px;">Manual &amp; Discovered</div>
                <div class="obj-title">Wire Device</div>
              </div>
            </div>

            <div class="wire-field">
              <label>Preset</label>
              <select id="w-preset" class="select sm full">
                <option value="">Select preset...</option>
                ${presets.map(p => `<option value="${esc(p.id)}" ${ui.wirePresetId === p.id ? 'selected' : ''}>${esc(p.label)}</option>`).join('')}
              </select>
            </div>

            <div class="wire-field">
              <label>Protocol</label>
              <select id="w-proto" class="select sm full">
                ${[
                  ['Wled', 'WLED LAN'],
                  ['GoveeLan', 'Govee LAN'],
                  ['LifxLan', 'LIFX LAN'],
                  ['YeelightLan', 'Yeelight LAN'],
                  ['ArtNet', 'Art-Net DMX'],
                  ['Sacn', 'sACN E1.31'],
                  ['BleStrip', 'Bluetooth Strip'],
                  ['SerialAdalight', 'Serial Adalight'],
                  ['HidTemplate', 'Custom USB HID'],
                ].map(([k, lbl]) => `<option value="${k}" ${w.protocol === k ? 'selected' : ''}>${lbl}</option>`).join('')}
              </select>
            </div>

            <div class="wire-field">
              <label>Name</label>
              <input id="w-name" class="input sm full" placeholder="Desk Strip" value="${esc(w.name)}" />
            </div>

            <div class="wire-grid-2">
              <div class="wire-field">
                <label>Brand</label>
                <input id="w-brand" class="input sm full" list="brand-list" value="${esc(w.brand)}" />
              </div>
              <div class="wire-field">
                <label>Category</label>
                <select id="w-kind" class="select sm full">
                  ${KIND_OPTIONS.map(([k, lbl]) => `<option value="${k}" ${w.kind === k ? 'selected' : ''}>${esc(lbl)}</option>`).join('')}
                </select>
              </div>
            </div>

            ${w.protocol === 'Wled' ? `
              <div class="wire-field">
                <label>Host / IP</label>
                <input id="w-host" class="input sm full mono" placeholder="192.168.1.50" value="${esc(w.host)}" />
              </div>
              <div class="wire-grid-2">
                <div class="wire-field">
                  <label>DDP Port</label>
                  <input id="w-port" class="input sm full mono" type="number" value="${w.port || 4048}" />
                </div>
                <div class="wire-field">
                  <label>LEDs</label>
                  <input id="w-leds" class="input sm full mono" type="number" min="1" max="2048" value="${w.leds || 30}" />
                </div>
              </div>` : ''}

            ${w.protocol === 'GoveeLan' ? `
              <div class="wire-grid-2">
                <div class="wire-field">
                  <label>Host / IP</label>
                  <input id="w-host" class="input sm full mono" placeholder="192.168.1.74" value="${esc(w.host)}" />
                </div>
                <div class="wire-field">
                  <label>UDP Port</label>
                  <input id="w-port" class="input sm full mono" type="number" value="${w.port || 4003}" />
                </div>
              </div>` : ''}

            ${w.protocol === 'LifxLan' ? `
              <div class="wire-grid-2">
                <div class="wire-field">
                  <label>Host / IP</label>
                  <input id="w-host" class="input sm full mono" placeholder="192.168.1.80" value="${esc(w.host)}" />
                </div>
                <div class="wire-field">
                  <label>Port</label>
                  <input id="w-port" class="input sm full mono" type="number" value="${w.port || 56700}" />
                </div>
              </div>` : ''}

            ${w.protocol === 'YeelightLan' ? `
              <div class="wire-grid-2">
                <div class="wire-field">
                  <label>Host / IP</label>
                  <input id="w-host" class="input sm full mono" placeholder="192.168.1.85" value="${esc(w.host)}" />
                </div>
                <div class="wire-field">
                  <label>Port</label>
                  <input id="w-port" class="input sm full mono" type="number" value="${w.port || 55443}" />
                </div>
              </div>` : ''}

            ${w.protocol === 'ArtNet' ? `
              <div class="wire-grid-2">
                <div class="wire-field">
                  <label>Host / IP</label>
                  <input id="w-host" class="input sm full mono" placeholder="192.168.1.90" value="${esc(w.host)}" />
                </div>
                <div class="wire-field">
                  <label>Port</label>
                  <input id="w-port" class="input sm full mono" type="number" value="${w.port || 6454}" />
                </div>
              </div>
              <div class="wire-grid-2">
                <div class="wire-field">
                  <label>Universe</label>
                  <input id="w-univ" class="input sm full mono" type="number" min="0" max="32767" value="${w.universe ?? 0}" />
                </div>
                <div class="wire-field">
                  <label>Start Ch</label>
                  <input id="w-startch" class="input sm full mono" type="number" min="1" max="510" value="${w.start_channel || 1}" />
                </div>
              </div>
              <div class="wire-field">
                <label>LEDs</label>
                <input id="w-leds" class="input sm full mono" type="number" min="1" max="4096" value="${w.leds || 30}" />
              </div>` : ''}

            ${w.protocol === 'Sacn' ? `
              <div class="wire-grid-2">
                <div class="wire-field">
                  <label>Host / IP</label>
                  <input id="w-host" class="input sm full mono" placeholder="Multicast" value="${esc(w.host)}" />
                </div>
                <div class="wire-field">
                  <label>Port</label>
                  <input id="w-port" class="input sm full mono" type="number" value="${w.port || 5568}" />
                </div>
              </div>
              <div class="wire-grid-2">
                <div class="wire-field">
                  <label>Universe</label>
                  <input id="w-univ" class="input sm full mono" type="number" min="1" max="63999" value="${w.universe || 1}" />
                </div>
                <div class="wire-field">
                  <label>Start Ch</label>
                  <input id="w-startch" class="input sm full mono" type="number" min="1" max="510" value="${w.start_channel || 1}" />
                </div>
              </div>
              <div class="wire-field">
                <label>LEDs</label>
                <input id="w-leds" class="input sm full mono" type="number" min="1" max="4096" value="${w.leds || 30}" />
              </div>` : ''}

            ${w.protocol === 'BleStrip' ? `
              <div class="wire-field">
                <label>Bluetooth Address</label>
                <input id="w-addr" class="input sm full mono" placeholder="BE:16:A8:41:09:2C" value="${esc(w.address)}" />
              </div>
              <div class="wire-field">
                <label>Controller</label>
                <select id="w-variant" class="select sm full">
                  ${[['ElkBledom', 'ELK-BLEDOM'], ['Melk', 'MELK'], ['Triones', 'Triones'], ['MagicHome', 'MagicHome']].map(([k, lbl]) => `<option value="${k}" ${w.variant === k ? 'selected' : ''}>${lbl}</option>`).join('')}
                </select>
              </div>` : ''}

            ${w.protocol === 'SerialAdalight' ? `
              <div class="wire-grid-2">
                <div class="wire-field">
                  <label>COM Port</label>
                  <input id="w-com" class="input sm full mono" placeholder="COM3" value="${esc(w.serial_port)}" />
                </div>
                <div class="wire-field">
                  <label>Baud</label>
                  <select id="w-baud" class="select sm full mono">
                    ${[115200, 230400, 500000, 1000000].map(b => `<option value="${b}" ${Number(w.baud) === b ? 'selected' : ''}>${b}</option>`).join('')}
                  </select>
                </div>
              </div>
              <div class="wire-field">
                <label>LEDs</label>
                <input id="w-leds" class="input sm full mono" type="number" min="1" max="2048" value="${w.leds || 30}" />
              </div>` : ''}

            ${w.protocol === 'HidTemplate' ? `
              <div class="wire-grid-2">
                <div class="wire-field">
                  <label>VID (Hex)</label>
                  <input id="w-vid" class="input sm full mono" placeholder="046D" value="${esc(w.vid)}" />
                </div>
                <div class="wire-field">
                  <label>PID (Hex)</label>
                  <input id="w-pid" class="input sm full mono" placeholder="0AB5" value="${esc(w.pid)}" />
                </div>
              </div>
              <div class="wire-grid-2">
                <div class="wire-field">
                  <label>Usage Page</label>
                  <input id="w-up" class="input sm full mono" placeholder="FF00" value="${esc(w.usage_page)}" />
                </div>
                <div class="wire-field">
                  <label>Report Size</label>
                  <input id="w-rsize" class="input sm full mono" type="number" value="${w.report_size || 64}" />
                </div>
              </div>
              <div class="wire-field">
                <label>Packet Template</label>
                <input id="w-tpl" class="input sm full mono" placeholder="51 28 03 00 00 64 {r} {g} {b}" value="${esc(w.packet_template)}" />
              </div>
              <div class="field" style="padding:4px 0;">
                <span class="field-label">Feature Report</span>
                <label class="switch"><input id="w-feat" type="checkbox" ${w.use_feature_report ? 'checked' : ''} /><span class="switch-track"></span></label>
              </div>` : ''}

            <div class="wire-field">
              <label>Color Order</label>
              <select id="w-order" class="select sm full">
                ${['Rgb', 'Rbg', 'Grb', 'Gbr', 'Brg', 'Bgr'].map(o => `<option value="${o}" ${w.colour_order === o ? 'selected' : ''}>${o.toUpperCase()}</option>`).join('')}
              </select>
            </div>

            <div class="divider"></div>
            <div class="row" style="gap:8px;">
              <button id="w-test" class="btn sm" style="flex:1;" type="button">Test Pulse</button>
              <button id="w-save" class="btn sm primary" style="flex:1;" type="button">Wire Device</button>
            </div>
          </aside>
        </div>
      `;

      body.querySelectorAll('[data-dflt]').forEach(b => b.onclick = () => {
        ui.devFilter = b.dataset.dflt;
        ui.selectedDiscIdx = -1;
        render();
      });
      const emptyScan = document.getElementById('disc-empty-scan');
      if (emptyScan) emptyScan.onclick = () => ipc('scanDevices');

      const PRESET_PROTO_MAP = {
        hid: 'HidTemplate',
        wled: 'Wled',
        govee: 'GoveeLan',
        lifx: 'LifxLan',
        yeelight: 'YeelightLan',
        artnet: 'ArtNet',
        sacn: 'Sacn',
        serial: 'SerialAdalight',
        ble: 'BleStrip',
      };

      const presetSel = document.getElementById('w-preset');
      if (presetSel) {
        presetSel.onchange = e => {
          const pid = e.target.value;
          ui.wirePresetId = pid;
          const p = presets.find(x => x.id === pid);
          if (!p) { render(); return; }
          const proto = PRESET_PROTO_MAP[p.protocol] || 'HidTemplate';
          w.protocol = proto;
          if (!w.name || w.name === ui.wirePresetName) {
            w.name = p.label || '';
          }
          ui.wirePresetName = p.label || '';
          w.brand = p.brand || 'Custom';
          w.kind = p.kind || 'LightStrip';
          w.port = p.default_port || (
            proto === 'Wled' ? 4048
              : proto === 'GoveeLan' ? 4003
                : proto === 'LifxLan' ? 56700
                  : proto === 'YeelightLan' ? 55443
                    : proto === 'ArtNet' ? 6454
                      : proto === 'Sacn' ? 5568
                        : 0
          );
          w.baud = p.default_baud || 115200;
          w.leds = p.leds || 30;
          w.vid = p.vid != null ? p.vid.toString(16).toUpperCase().padStart(4, '0') : '';
          w.pid = p.pid != null ? p.pid.toString(16).toUpperCase().padStart(4, '0') : '';
          w.usage_page = p.usage_page ? p.usage_page.toString(16).toUpperCase().padStart(4, '0') : '';
          w.interface = p.interface != null ? p.interface : -1;
          w.report_id = p.report_id || 0;
          w.report_size = p.report_size || 64;
          w.use_feature_report = !!p.use_feature_report;
          w.packet_template = p.packet_template || '00 {r} {g} {b}';
          w.colour_order = p.colour_order || 'Rgb';
          w.universe = proto === 'Sacn' ? 1 : 0;
          w.start_channel = 1;
          render();
        };
      }

      const fillFromItem = (item, idx) => {
        ui.selectedDiscIdx = idx;
        if (item.protocol === 'LampArray') {
          ipc('rescanHardware');
          return;
        }
        w.protocol = item.protocol;
        w.name = item.name;
        ui.wirePresetName = '';
        ui.wirePresetId = '';
        w.brand = item.brand || 'Custom';
        w.kind = item.kind || 'LightStrip';
        if (item.host) w.host = item.host;
        if (item.port) w.port = item.port;
        if (item.leds) w.leds = item.leds;
        if (item.ble_address) w.address = item.ble_address;
        if (item.ble_variant) w.variant = item.ble_variant;
        if (item.serial_port) w.serial_port = item.serial_port;
        if (item.protocol === 'ArtNet') {
          const um = String(item.detail || '').match(/Universe\s+(\d+)/i);
          w.universe = um ? parseInt(um[1], 10) : 0;
          w.start_channel = 1;
        } else if (item.protocol === 'Sacn') {
          w.universe = 1;
          w.start_channel = 1;
        }
        if (item.vid != null) w.vid = item.vid.toString(16).toUpperCase().padStart(4, '0');
        if (item.pid != null) w.pid = item.pid.toString(16).toUpperCase().padStart(4, '0');
        if (item.usage_page != null) w.usage_page = item.usage_page.toString(16).toUpperCase().padStart(4, '0');
        if (item.interface != null) w.interface = item.interface;
        if (item.vid != null && presets.length > 0) {
          const matched = presets.find(p => p.vid === item.vid && item.pid != null && p.pid === item.pid)
            || presets.find(p => p.vid === item.vid);
          if (matched) {
            ui.wirePresetId = matched.id;
            if (matched.packet_template) w.packet_template = matched.packet_template;
            if (matched.report_size) w.report_size = matched.report_size;
            w.use_feature_report = !!matched.use_feature_report;
            if (matched.report_id != null) w.report_id = matched.report_id;
          }
        }
        render();
      };
      body.querySelectorAll('[data-disc-idx]').forEach(row => {
        const idx = parseInt(row.dataset.discIdx, 10);
        row.onclick = () => { if (filtered[idx]) fillFromItem(filtered[idx], idx); };
      });

      const readWireForm = () => {
        w.protocol = document.getElementById('w-proto').value;
        w.name = document.getElementById('w-name').value.trim();
        w.brand = document.getElementById('w-brand').value.trim() || 'Custom';
        w.kind = document.getElementById('w-kind').value;
        w.colour_order = document.getElementById('w-order').value;
        const g = id => document.getElementById(id);
        if (g('w-host')) w.host = g('w-host').value.trim();
        if (g('w-port')) w.port = parseInt(g('w-port').value, 10) || 0;
        if (g('w-leds')) w.leds = parseInt(g('w-leds').value, 10) || 1;
        if (g('w-univ')) {
          const rawU = parseInt(g('w-univ').value, 10);
          w.universe = w.protocol === 'Sacn'
            ? clamp(Number.isNaN(rawU) ? 1 : rawU, 1, 63999)
            : clamp(Number.isNaN(rawU) ? 0 : rawU, 0, 32767);
        }
        if (g('w-startch')) w.start_channel = clamp(parseInt(g('w-startch').value, 10) || 1, 1, 510);
        if (g('w-addr')) w.address = g('w-addr').value.trim();
        if (g('w-variant')) w.variant = g('w-variant').value;
        if (g('w-com')) w.serial_port = g('w-com').value.trim();
        if (g('w-baud')) w.baud = parseInt(g('w-baud').value, 10) || 115200;
        if (g('w-vid')) w.vid = g('w-vid').value.trim();
        if (g('w-pid')) w.pid = g('w-pid').value.trim();
        if (g('w-up')) w.usage_page = g('w-up').value.trim();
        if (g('w-rsize')) w.report_size = parseInt(g('w-rsize').value, 10) || 64;
        if (g('w-tpl')) w.packet_template = g('w-tpl').value.trim();
        if (g('w-feat')) w.use_feature_report = g('w-feat').checked;
        return { ...w };
      };

      document.getElementById('w-proto').onchange = e => {
        w.protocol = e.target.value;
        ui.wirePresetId = '';
        if (w.protocol === 'Wled') { w.port = 4048; w.brand = 'WLED'; }
        else if (w.protocol === 'GoveeLan') { w.port = 4003; w.brand = 'Govee'; }
        else if (w.protocol === 'LifxLan') { w.port = 56700; w.brand = 'LIFX'; }
        else if (w.protocol === 'YeelightLan') { w.port = 55443; w.brand = 'Yeelight'; }
        else if (w.protocol === 'ArtNet') { w.port = 6454; w.universe = 0; w.start_channel = 1; w.brand = 'Art-Net'; }
        else if (w.protocol === 'Sacn') { w.port = 5568; w.universe = 1; w.start_channel = 1; w.brand = 'sACN'; }
        else if (w.protocol === 'BleStrip') { w.brand = w.variant || 'ELK-BLEDOM'; }
        else if (w.protocol === 'SerialAdalight') { w.brand = 'DIY Serial'; }
        render();
      };
      document.getElementById('w-test').onclick = () => ipc('testCustomDevice', readWireForm());
      document.getElementById('w-save').onclick = () => ipc('addCustomDevice', readWireForm());
    }
  }

  /* ---------- View 6: Cooling ---------- */
  function renderCooling(ws) {
    const f = state.fans || { temps: [], board_fans: [], gpu_fans: [], errors: [] };
    const gpuLabel = f.gpu_name || 'GPU';
    const allFans = [
      ...(f.board_fans || []).filter(b => b.rpm > 0 || b.index === 0).map(b => ({
        key: `board:${b.index}`, kind: 'board', id: b.index, name: b.name, rpm: b.rpm,
        level: null, min: b.min_duty, mode: b.mode, sensorTemp: f.cpu_temp, sensorName: 'CPU',
      })),
      ...(f.gpu_fans || []).map((g, i) => ({
        key: `gpu:${g.cooler_id}`, kind: 'gpu', id: g.cooler_id, name: g.name || `${gpuLabel} Fan ${i + 1}`, rpm: g.rpm,
        level: g.level, min: Math.max(30, g.min_level || 30), mode: g.mode, sensorTemp: f.gpu_temp, sensorName: 'GPU',
      })),
    ];
    let sel = allFans.find(x => x.key === ui.selectedFan) || allFans[0] || null;
    if (sel) ui.selectedFan = sel.key;

    const cards = [
      ...(f.temps || []).slice(0, 3).map(t => ({ label: t.name, val: t.c })),
      ...(f.gpu_temp != null ? [{ label: gpuLabel, val: f.gpu_temp }] : []),
    ];

    ws.innerHTML = `
      <header class="ws-header">
        <div class="ws-title-group">
          <svg class="rail-svg" style="opacity:0.9;" viewBox="0 0 24 24"><circle cx="12" cy="12" r="2.2"/><path d="M12 9.8C12 6 14.8 3.5 17 4.8c2 1.2 1 4.5-2.8 5.2M14.2 12c3.8 0 6.3 2.8 5 5-1.2 2-4.5 1-5.2-2.8M12 14.2c0 3.8-2.8 6.3-5 5-2-1.2-1-4.5 2.8-5.2M9.8 12C6 12 3.5 9.2 4.8 7c1.2-2 4.5-1 5.2 2.8"/></svg>
          <h1 class="ws-title">Cooling</h1>
          <span class="ws-meta">${plural(allFans.length, 'fan')}</span>
        </div>
        <div class="ws-actions">
          <div class="seg" role="group" aria-label="Cooling presets">
            <button class="seg-btn" data-fpreset="auto" type="button">BIOS Auto</button>
            <button class="seg-btn" data-fpreset="silent" type="button">Silent</button>
            <button class="seg-btn" data-fpreset="standard" type="button">Standard</button>
            <button class="seg-btn" data-fpreset="aggressive" type="button">Turbo</button>
            <button class="seg-btn" data-fpreset="max" type="button">Full 100%</button>
          </div>
        </div>
      </header>

      <div class="cooling-wrap">
        ${f.overheat ? '<div class="alert bad" style="margin:10px 18px 0;"><span>CPU overheat protection active (≥85 °C) — fans forced to 100%.</span></div>' : ''}
        ${f.gpu_overheat ? '<div class="alert bad" style="margin:10px 18px 0;"><span>GPU overheat protection active (≥83 °C) — fans forced to 100%.</span></div>' : ''}
        ${(f.errors || []).map(e => `<div class="alert warn" style="margin:10px 18px 0;"><span>${esc(e)}</span></div>`).join('')}

        <div class="sensor-strip">
          ${cards.map((c, idx) => {
            const col = c.val >= 80 ? 'var(--bad)' : c.val >= 65 ? 'var(--warn)' : 'var(--ok)';
            return `<div class="sensor-tile" data-sensor-idx="${idx}">
              <div class="rt-k">${esc(c.label)}</div>
              <div class="sensor-val" style="color:${col};">${c.val}°C</div>
              <div class="sensor-bar"><div class="sensor-fill" style="width:${clamp(c.val, 0, 100)}%;background:${col};"></div></div>
            </div>`;
          }).join('')}
        </div>

        ${sel ? `
          <div class="cooling-split">
            <div class="fan-list">
              <div class="sec-label" style="padding:12px 16px 6px;margin:0;">Fan Channels</div>
              ${allFans.map(item => {
                const mLbl = item.mode.kind === 'fixed' ? `Fixed ${item.mode.fixed}%` : item.mode.kind === 'curve' ? 'Smart Curve' : 'BIOS Auto';
                const dur = item.rpm > 0 ? Math.max(0.45, Math.min(3.5, 2800 / item.rpm)).toFixed(2) + 's' : '0s';
                return `<button class="fan-row ${item.key === sel.key ? 'active' : ''}" data-sfan="${esc(item.key)}" type="button">
                  <div class="row-between" style="flex-wrap:nowrap;gap:8px;width:100%;">
                    <div class="row" style="gap:7px;flex-wrap:nowrap;min-width:0;flex:1;">
                      <svg class="fan-blade" style="--fan-dur:${dur};${item.rpm === 0 ? 'animation:none;' : ''}" viewBox="0 0 24 24"><circle cx="12" cy="12" r="2.2"/><path d="M12 9.8C12 6 14.8 3.5 17 4.8c2 1.2 1 4.5-2.8 5.2M14.2 12c3.8 0 6.3 2.8 5 5-1.2 2-4.5 1-5.2-2.8M12 14.2c0 3.8-2.8 6.3-5 5-2-1.2-1-4.5 2.8-5.2M9.8 12C6 12 3.5 9.2 4.8 7c1.2-2 4.5-1 5.2 2.8"/></svg>
                      <strong style="font-size:12.5px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${esc(item.name)}</strong>
                    </div>
                    <span class="mono muted fan-rpm-val" style="font-size:11px;white-space:nowrap;flex-shrink:0;">${item.rpm} RPM</span>
                  </div>
                  <div class="muted fan-sub-val" style="font-size:11px;padding-left:22px;">${item.level != null ? `${item.level}% · ` : ''}${mLbl}</div>
                </button>`;
              }).join('')}
            </div>

            <div class="curve-pane">
              <div class="curve-head">
                <div>
                  <input id="fan-name-inp" class="fan-name-edit" value="${esc(sel.name)}" aria-label="Fan channel name" />
                  <div id="curve-head-meta" class="muted mono" style="font-size:11.5px;margin-top:2px;">${sel.rpm} RPM · Floor ${sel.min}% · ${sel.sensorName} ${sel.sensorTemp != null ? sel.sensorTemp + '°C' : '—'}</div>
                </div>
                <div class="row" style="gap:8px;">
                  ${state.fans && state.fans.board_writable === false && sel.kind === 'board' ? '<span class="tag readonly-pill">Read-only</span>' : ''}
                  <div class="seg">
                    <button class="seg-btn ${sel.mode.kind === 'auto' ? 'active' : ''}" data-fmode="auto" type="button">Auto</button>
                    <button class="seg-btn ${sel.mode.kind === 'curve' ? 'active' : ''}" data-fmode="curve" type="button">Curve</button>
                    <button class="seg-btn ${sel.mode.kind === 'fixed' ? 'active' : ''}" data-fmode="fixed" type="button">Fixed</button>
                  </div>
                </div>
              </div>

              <div class="curve-body">
                ${sel.mode.kind === 'fixed' ? `
                  <div class="slider-inline" style="max-width:520px;width:100%;margin:0 auto;">
                    <input id="fan-fixed-sl" type="range" min="${sel.min}" max="100" step="1" value="${sel.mode.fixed}" />
                    <span id="fan-fixed-val" class="slider-val" style="font-size:14px;">${sel.mode.fixed}%</span>
                  </div>` : ''}

                ${sel.mode.kind === 'curve' ? `<svg id="fan-curve-svg" class="curve-svg" viewBox="0 0 600 250"></svg>` : ''}

                ${sel.mode.kind === 'auto' ? `<span class="tag">BIOS Auto</span>` : ''}
              </div>

              ${sel.mode.kind === 'curve' ? `
                <div class="curve-pts">
                  ${sel.mode.points.map((pt, idx) => `
                    <div class="curve-pt-cell" data-pt-cell="${idx}">
                      <span class="rt-k">P${idx + 1}</span>
                      <span class="curve-pt-edits">
                        <input class="curve-pt-inp" data-pt-t="${idx}" type="number" min="20" max="100" value="${pt[0]}" aria-label="P${idx + 1} temperature" /><span class="curve-pt-unit">°C</span>
                        <span class="curve-pt-unit">→</span>
                        <input class="curve-pt-inp" data-pt-d="${idx}" type="number" min="${sel.min}" max="100" value="${Math.max(sel.min, pt[1])}" aria-label="P${idx + 1} fan duty" /><span class="curve-pt-unit">%</span>
                      </span>
                    </div>`).join('')}
                </div>` : ''}
            </div>
          </div>` : ''}
      </div>
    `;

    ws.querySelectorAll('[data-fpreset]').forEach(b => b.onclick = () => ipc('fanPreset', { preset: b.dataset.fpreset }));
    ws.querySelectorAll('[data-sfan]').forEach(b => b.onclick = () => { ui.selectedFan = b.dataset.sfan; render(); });
    if (sel) {
      const fnInp = document.getElementById('fan-name-inp');
      if (fnInp) fnInp.onchange = () => ipc('setFanName', { key: sel.key, name: fnInp.value.trim() });
      ws.querySelectorAll('[data-fmode]').forEach(b => b.onclick = () => {
        const m = b.dataset.fmode;
        if (m === 'auto') ipc('setFanMode', { kind: sel.kind, id: sel.id, mode: 'auto' });
        else if (m === 'fixed') ipc('setFanMode', { kind: sel.kind, id: sel.id, mode: 'fixed', fixed: Math.max(sel.min, 75) });
        else ipc('setFanMode', { kind: sel.kind, id: sel.id, mode: 'curve', points: [[35, sel.min], [55, Math.min(100, sel.min + 18)], [70, 88], [80, 100]] });
      });
      const fsl = document.getElementById('fan-fixed-sl');
      if (fsl) {
        fsl.oninput = () => document.getElementById('fan-fixed-val').textContent = `${fsl.value}%`;
        fsl.onchange = () => ipc('setFanMode', { kind: sel.kind, id: sel.id, mode: 'fixed', fixed: parseInt(fsl.value, 10) });
      }
      const csvg = document.getElementById('fan-curve-svg');
      if (csvg && sel.mode.kind === 'curve') mountFanCurve(csvg, sel);
    }
  }

  function mountFanCurve(svg, fan) {
    const W = 600, H = 250, padL = 44, padR = 18, padT = 18, padB = 30;
    const pw = W - padL - padR, ph = H - padT - padB;
    const pts = fan.mode.points.map(p => [p[0], Math.max(fan.min, p[1])]);
    const toX = t => padL + ((t - 20) / 80) * pw;
    const toY = d => padT + ph - (d / 100) * ph;
    let dragIdx = -1;
    let hoverIdx = -1;
    let hoverPos = null;

    function syncPointCells() {
      pts.forEach((p, idx) => {
        const cell = document.querySelector(`[data-pt-cell="${idx}"]`);
        if (cell) cell.classList.toggle('active', idx === dragIdx || idx === hoverIdx);
        const ti = document.querySelector(`[data-pt-t="${idx}"]`);
        const di = document.querySelector(`[data-pt-d="${idx}"]`);
        if (ti && document.activeElement !== ti) ti.value = p[0];
        if (di && document.activeElement !== di) di.value = p[1];
      });
    }

    function commitPoints() {
      ipc('setFanMode', { kind: fan.kind, id: fan.id, mode: 'curve', points: [...pts].sort((a, b) => a[0] - b[0]) });
    }

    document.querySelectorAll('[data-pt-t]').forEach(inp => {
      inp.onchange = () => {
        const idx = parseInt(inp.dataset.ptT, 10);
        if (!pts[idx]) return;
        pts[idx][0] = clamp(parseInt(inp.value, 10) || 20, 20, 100);
        draw();
        commitPoints();
      };
    });
    document.querySelectorAll('[data-pt-d]').forEach(inp => {
      inp.onchange = () => {
        const idx = parseInt(inp.dataset.ptD, 10);
        if (!pts[idx]) return;
        pts[idx][1] = clamp(parseInt(inp.value, 10) || fan.min, fan.min, 100);
        draw();
        commitPoints();
      };
    });

    function draw() {
      const sorted = [...pts].sort((a, b) => a[0] - b[0]);
      const linePts = [[20, sorted[0][1]], ...sorted, [100, sorted[sorted.length - 1][1]]];
      const dPath = linePts.map((p, i) => `${i === 0 ? 'M' : 'L'}${toX(p[0]).toFixed(1)},${toY(p[1]).toFixed(1)}`).join(' ');
      const areaPath = `${dPath} L${toX(100)},${toY(0)} L${toX(20)},${toY(0)} Z`;
      const floorY = toY(fan.min);

      let liveSvg = '';
      if (fan.sensorTemp != null) {
        const lx = toX(clamp(fan.sensorTemp, 20, 100));
        let ld = sorted[sorted.length - 1][1];
        if (fan.sensorTemp <= sorted[0][0]) ld = sorted[0][1];
        else {
          for (let i = 0; i < sorted.length - 1; i++) {
            const [t0, d0] = sorted[i], [t1, d1] = sorted[i + 1];
            if (fan.sensorTemp <= t1) { ld = t1 > t0 ? Math.round(d0 + (d1 - d0) * ((fan.sensorTemp - t0) / (t1 - t0))) : d1; break; }
          }
        }
        const ly = toY(ld);
        liveSvg = `<line x1="${lx}" y1="${padT}" x2="${lx}" y2="${padT + ph}" stroke="var(--ok)" stroke-dasharray="3 3" stroke-width="1.2"/>
          <circle cx="${lx}" cy="${ly}" r="5" fill="var(--ok)" stroke="#fff" stroke-width="1.5"/>`;
      }

      /* Floating precision crosshair + coordinate pill on drag or hover */
      let tipSvg = '';
      const activeIdx = dragIdx >= 0 ? dragIdx : hoverIdx;
      if (activeIdx >= 0 && pts[activeIdx]) {
        const [ptT, ptD] = pts[activeIdx];
        const px = toX(ptT), py = toY(ptD);
        const pillW = 88, pillH = 22;
        const bx = clamp(px - pillW / 2, padL + 2, padL + pw - pillW - 2);
        const by = py > padT + 34 ? py - 32 : py + 14;
        tipSvg = `
          <line x1="${px}" y1="${padT}" x2="${px}" y2="${padT + ph}" stroke="var(--ink-2)" stroke-opacity="0.3" stroke-dasharray="2 3"/>
          <line x1="${padL}" y1="${py}" x2="${padL + pw}" y2="${py}" stroke="var(--ink-2)" stroke-opacity="0.3" stroke-dasharray="2 3"/>
          <rect x="${bx}" y="${by}" width="${pillW}" height="${pillH}" rx="2" fill="var(--surface-2)" stroke="var(--accent)" stroke-width="1"/>
          <text x="${bx + pillW / 2}" y="${by + 14.5}" fill="var(--ink)" font-size="10.5" font-weight="600" text-anchor="middle" font-family="Cascadia Mono,Consolas,monospace">${ptT}°C · ${ptD}%</text>`;
      } else if (hoverPos) {
        const hx = toX(hoverPos.t), hy = toY(hoverPos.d);
        const pillW = 84, pillH = 20;
        const bx = clamp(hx + 10, padL + 2, padL + pw - pillW - 2);
        const by = clamp(hy - 24, padT + 2, padT + ph - pillH - 2);
        tipSvg = `
          <line x1="${hx}" y1="${padT}" x2="${hx}" y2="${padT + ph}" stroke="var(--seam-hi)" stroke-dasharray="2 3"/>
          <line x1="${padL}" y1="${hy}" x2="${padL + pw}" y2="${hy}" stroke="var(--seam-hi)" stroke-dasharray="2 3"/>
          <rect x="${bx}" y="${by}" width="${pillW}" height="${pillH}" rx="2" fill="var(--surface)" stroke="var(--seam-hi)" stroke-width="1"/>
          <text x="${bx + pillW / 2}" y="${by + 13.5}" fill="var(--ink-2)" font-size="10" text-anchor="middle" font-family="Cascadia Mono,Consolas,monospace">${hoverPos.t}°C · ${hoverPos.d}%</text>`;
      }

      svg.innerHTML = `
        <defs><linearGradient id="cg" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="var(--accent)" stop-opacity="0.28"/><stop offset="100%" stop-color="var(--accent)" stop-opacity="0.02"/></linearGradient></defs>
        ${[0, 25, 50, 75, 100].map(v => `<line x1="${padL}" y1="${toY(v)}" x2="${padL + pw}" y2="${toY(v)}" stroke="var(--seam)"/><text x="${padL - 8}" y="${toY(v) + 4}" fill="var(--muted)" font-size="10.5" text-anchor="end" font-family="Cascadia Mono,Consolas,monospace">${v}%</text>`).join('')}
        ${[20, 40, 60, 80, 100].map(t => `<line x1="${toX(t)}" y1="${padT}" x2="${toX(t)}" y2="${padT + ph}" stroke="var(--seam)"/><text x="${toX(t)}" y="${H - 10}" fill="var(--muted)" font-size="10.5" text-anchor="middle" font-family="Cascadia Mono,Consolas,monospace">${t}°C</text>`).join('')}
        <line x1="${padL}" y1="${floorY}" x2="${padL + pw}" y2="${floorY}" stroke="var(--warn)" stroke-dasharray="4 4" stroke-opacity="0.7"/>
        <text x="${padL + pw - 4}" y="${floorY + 13}" fill="var(--warn)" font-size="10" text-anchor="end" font-family="Segoe UI Variable Text,Segoe UI,sans-serif">Min floor ${fan.min}%</text>
        <path d="${areaPath}" fill="url(#cg)"/>
        <path d="${dPath}" fill="none" stroke="var(--accent)" stroke-width="2.2" stroke-linejoin="round"/>
        <g id="curve-live-group">${liveSvg}</g>
        ${pts.map((p, idx) => `<circle data-pt="${idx}" cx="${toX(p[0])}" cy="${toY(p[1])}" r="${idx === activeIdx ? 8.5 : 7}" fill="var(--accent)" stroke="#fff" stroke-width="2" style="cursor:${dragIdx === idx ? 'grabbing' : 'grab'};"/>`).join('')}
        ${tipSvg}
      `;

      svg.querySelectorAll('[data-pt]').forEach(el => {
        const i = parseInt(el.dataset.pt, 10);
        el.onpointerenter = () => { if (dragIdx < 0) { hoverIdx = i; draw(); } };
        el.onpointerleave = () => { if (dragIdx < 0 && hoverIdx === i) { hoverIdx = -1; draw(); } };
        el.onpointerdown = e => {
          dragIdx = i;
          ui.draggingCurve = true;
          svg.setPointerCapture(e.pointerId);
          draw();
        };
      });
      syncPointCells();
    }

    svg.onpointermove = e => {
      const rect = svg.getBoundingClientRect();
      const sx = (e.clientX - rect.left) * (W / rect.width);
      const sy = (e.clientY - rect.top) * (H / rect.height);
      const curT = clamp(Math.round(20 + ((sx - padL) / pw) * 80), 20, 100);
      const curD = clamp(Math.round(100 - ((sy - padT) / ph) * 100), fan.min, 100);
      if (dragIdx >= 0) {
        pts[dragIdx][0] = curT;
        pts[dragIdx][1] = curD;
        draw();
      } else if (sx >= padL && sx <= padL + pw && sy >= padT && sy <= padT + ph) {
        hoverPos = { t: curT, d: curD };
        draw();
      } else if (hoverPos) {
        hoverPos = null;
        draw();
      }
    };
    svg.onpointerleave = () => {
      if (dragIdx < 0 && (hoverPos || hoverIdx >= 0)) {
        hoverPos = null;
        hoverIdx = -1;
        draw();
      }
    };
    svg.onpointerup = () => {
      if (dragIdx < 0) return;
      dragIdx = -1;
      ui.draggingCurve = false;
      draw();
      commitPoints();
    };
    draw();
  }

  /* ---------- View 7: Settings ---------- */
  function renderSettings(ws) {
    const pNames = Object.keys(state.profiles || {});
    const logEntries = state.log || [];
    ws.innerHTML = `
      <header class="ws-header">
        <div class="ws-title-group">
          <svg class="rail-svg" style="opacity:0.9;" viewBox="0 0 24 24"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.08a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h.08a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.08a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>
          <h1 class="ws-title">Settings</h1>
          <span class="ws-meta">v0.3.0</span>
        </div>
      </header>

      <div class="settings-grid">
        <div class="about-band">
          <div class="about-brand">
            <img class="about-mark" src="/rgbit-mark.png" alt="RGBit" />
            <div class="row" style="gap:10px;align-items:baseline;">
              <span class="brand-wordmark" style="font-size:20px;"><span class="bw-r">R</span><span class="bw-g">G</span><span class="bw-b">B</span><span class="bw-it" style="font-size:18.5px;">it</span></span>
              <span class="tag mono preserve-case">v0.3.0</span>
            </div>
          </div>
          <div class="about-meta">
            <div class="about-stat">
              <span class="rt-k">Devices</span>
              <span class="mono" style="font-size:11.5px;">${(state.devices || []).length} connected</span>
            </div>
            <div class="about-stat">
              <span class="rt-k">Custom Wired</span>
              <span class="mono" style="font-size:11.5px;">${(state.custom_devices || []).length} saved</span>
            </div>
          </div>
        </div>
        <div class="settings-cell">
          <div class="sec-title" style="margin-bottom:8px;">Display &amp; Startup</div>
          <div class="field">
            <span class="field-label">Theme</span>
            <div class="seg">
              <button class="seg-btn ${state.dark_mode ? 'active' : ''}" data-set-theme="dark" type="button">Dark</button>
              <button class="seg-btn ${!state.dark_mode ? 'active' : ''}" data-set-theme="light" type="button">Light</button>
            </div>
          </div>
          <div class="field">
            <span class="field-label">Show Brands</span>
            <label class="switch"><input id="set-brands" type="checkbox" ${state.show_brands !== false ? 'checked' : ''} /><span class="switch-track"></span></label>
          </div>
          <div class="field">
            <span class="field-label">Peripheral Visuals</span>
            <label class="switch"><input id="set-visuals" type="checkbox" ${state.show_peripheral_visuals !== false ? 'checked' : ''} /><span class="switch-track"></span></label>
          </div>
          <div class="field">
            <span class="field-label">Reduce Motion</span>
            <label class="switch"><input id="set-motion" type="checkbox" ${state.reduce_motion ? 'checked' : ''} /><span class="switch-track"></span></label>
          </div>
          <div class="field">
            <span class="field-label">Start with Windows</span>
            <label class="switch"><input id="set-auto" type="checkbox" ${state.autostart ? 'checked' : ''} /><span class="switch-track"></span></label>
          </div>
          <div class="field">
            <span class="field-label">Start Minimized</span>
            <label class="switch"><input id="set-min" type="checkbox" ${state.start_minimized ? 'checked' : ''} /><span class="switch-track"></span></label>
          </div>
        </div>

        <div class="settings-cell">
          <div class="sec-title" style="margin-bottom:8px;">Profiles</div>
          <div class="row" style="margin-bottom:8px;">
            <input id="new-prof-name" class="input" style="flex:1;" placeholder="Profile name" />
            <button id="new-prof-btn" class="btn primary sm" type="button">Save Copy</button>
          </div>
          ${pNames.map(n => `
            <div class="field">
              <span class="field-label">${esc(n)}</span>
              <div class="row">
                ${n === state.active_profile ? '<span class="tag accent">Active</span>' : `<button class="btn sm" data-pload="${esc(n)}" type="button">Load</button>`}
                ${pNames.length > 1 ? `<button class="btn sm ghost" data-pdel="${esc(n)}" type="button">Delete</button>` : ''}
              </div>
            </div>`).join('')}
        </div>

        <div class="settings-cell">
          <div class="row-between" style="margin-bottom:8px;">
            <span class="sec-title">Detected Hardware</span>
            <button id="set-open-devices" class="btn sm" type="button">Manage</button>
          </div>
          ${(() => {
            const devs = state.devices || [];
            const rams = devs.filter(d => d.kind === 'Ram');
            const rows = devs.filter(d => d.kind !== 'Ram').map(d => ({ name: d.name, brand: d.brand, transport: d.transport, kind: d.kind, leds: d.led_count || 0 }));
            if (rams.length > 0) rows.push({
              name: rams.length === 1 ? rams[0].name : `Memory (${rams.length}× DIMM)`,
              brand: rams[0].brand,
              transport: rams[0].transport,
              kind: 'Ram',
              leds: rams.reduce((a, b) => a + (b.led_count || 0), 0),
            });
            return rows.map(d => `
              <div class="hw-inv-row">
                <div class="row" style="gap:7px;">
                  ${renderBrandBadge(d.brand, false)}
                  <span>${esc(d.name)}</span>
                </div>
                <span class="mono muted" style="font-size:11px;">${esc(d.transport || d.kind)}${d.leds ? ` · ${plural(d.leds, 'LED')}` : ''}</span>
              </div>`).join('') || '<div class="muted" style="font-size:12px;">No hardware detected</div>';
          })()}
        </div>

        <div class="settings-cell">
          <div class="sec-title" style="margin-bottom:8px;">Remote & Diagnostics</div>
          <div class="field">
            <span class="field-label">RGBit Remote</span>
            <button id="open-remote" class="btn sm" type="button">Open Remote</button>
          </div>
          <div class="field">
            <span class="field-label">Detection Log (${plural(logEntries.length, 'entry', 'entries')})</span>
            <button id="toggle-diag" class="btn sm" type="button">${ui.showDiag ? 'Hide' : 'Show'}</button>
          </div>
          ${ui.showDiag ? `<pre class="diag-pre">${esc(logEntries.join('\n') || 'No entries recorded.')}</pre>` : ''}
        </div>
      </div>
    `;

    ws.querySelectorAll('[data-set-theme]').forEach(b => b.onclick = () => ipc('setTheme', { dark: b.dataset.setTheme === 'dark' }));
    document.getElementById('set-brands').onchange = e => ipc('setDisplayOptions', { show_brands: e.target.checked });
    document.getElementById('set-visuals').onchange = e => ipc('setDisplayOptions', { show_peripheral_visuals: e.target.checked });
    document.getElementById('set-motion').onchange = e => ipc('setReduceMotion', { enabled: e.target.checked });
    document.getElementById('set-auto').onchange = e => ipc('setAutostart', { enabled: e.target.checked });
    document.getElementById('set-min').onchange = e => ipc('setStartMinimized', { enabled: e.target.checked });
    document.getElementById('set-open-devices').onclick = () => { ui.nav = 'devices'; render(); };
    document.getElementById('open-remote').onclick = () => ipc('launchRemote');
    document.getElementById('toggle-diag').onclick = () => { ui.showDiag = !ui.showDiag; render(); };
    document.getElementById('new-prof-btn').onclick = () => {
      const inp = document.getElementById('new-prof-name');
      if (inp.value.trim()) { ipc('createProfile', { name: inp.value.trim() }); inp.value = ''; }
    };
    ws.querySelectorAll('[data-pload]').forEach(b => b.onclick = () => ipc('setProfile', { name: b.dataset.pload }));
    ws.querySelectorAll('[data-pdel]').forEach(b => b.onclick = () => ipc('deleteProfile', { name: b.dataset.pdel }));
  }

  /* ---------- Persistent Rail & Frameless Window Controls ---------- */
  document.getElementById('profile-select').onchange = e => ipc('setProfile', { name: e.target.value });
  document.getElementById('btn-lights-rail').onclick = () => ipc('setLightsEnabled', { enabled: !(state && state.lights_enabled) });
  document.getElementById('btn-theme-toggle').onclick = () => ipc('setTheme', { dark: !(state && state.dark_mode) });
  document.getElementById('win-min').onclick = () => ipc('winMin');
  document.getElementById('win-max').onclick = () => ipc('winMax');
  document.getElementById('win-close').onclick = () => ipc('winClose');

  document.addEventListener('mousedown', e => {
    if (e.button !== 0) return;
    const hdr = e.target.closest('.ws-header, .rail-head');
    if (!hdr) return;
    if (e.target.closest('button, input, select, label, a, .seg')) return;
    ipc('winDrag');
  });
  document.addEventListener('dblclick', e => {
    const hdr = e.target.closest('.ws-header, .rail-head');
    if (!hdr) return;
    if (e.target.closest('button, input, select, label, a, .seg')) return;
    ipc('winMax');
  });

  ipc('ready');
})();
