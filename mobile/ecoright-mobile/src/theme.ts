import { Platform, TextStyle, ViewStyle } from 'react-native';

export type ThemeMode = 'system' | 'light' | 'dark';

export interface ThemeColors {
  bg: string;
  surface: string;
  surface2: string;
  surface3: string;
  ink: string;
  inkSoft: string;
  muted: string;
  line: string;
  brand: string;
  brandStrong: string;
  brandSoft: string;
  brandInk: string;
  accent: string;
  accentSoft: string;
  danger: string;
  dangerSoft: string;
  warn: string;
  warnSoft: string;
  white: string;
  overlay: string;
  recyclable: string;
  recyclableSoft: string;
  nonRecyclable: string;
  nonRecyclableSoft: string;
  garden: string;
  gardenSoft: string;
  special: string;
  specialSoft: string;
}

const light: ThemeColors = {
  bg: '#F4F6F1',
  surface: '#FFFFFF',
  surface2: '#EEF2EC',
  surface3: '#E4EBE3',
  ink: '#10231F',
  inkSoft: '#2C423C',
  muted: '#5D6F69',
  line: '#DDE6DF',
  brand: '#0F766E',
  brandStrong: '#0A5B55',
  brandSoft: '#D9F2EC',
  brandInk: '#064E47',
  accent: '#84CC16',
  accentSoft: '#ECF8D5',
  danger: '#C0392B',
  dangerSoft: '#FBE7E4',
  warn: '#B45309',
  warnSoft: '#FDF1DC',
  white: '#FFFFFF',
  overlay: 'rgba(8,18,16,0.55)',
  recyclable: '#2563EB',
  recyclableSoft: '#E5EDFF',
  nonRecyclable: '#475569',
  nonRecyclableSoft: '#E9EDF2',
  garden: '#15803D',
  gardenSoft: '#E2F5E8',
  special: '#C2410C',
  specialSoft: '#FFE9DF',
};

const dark: ThemeColors = {
  bg: '#0A1311',
  surface: '#111D1A',
  surface2: '#172521',
  surface3: '#1E2F2A',
  ink: '#E9F2EE',
  inkSoft: '#CFE0D9',
  muted: '#93A8A0',
  line: '#24352F',
  brand: '#2DD4BF',
  brandStrong: '#5EEAD4',
  brandSoft: '#10362F',
  brandInk: '#9FF5E4',
  accent: '#A3E635',
  accentSoft: '#223312',
  danger: '#F87171',
  dangerSoft: '#3A1A18',
  warn: '#FBBF24',
  warnSoft: '#382A10',
  white: '#FFFFFF',
  overlay: 'rgba(0,0,0,0.6)',
  recyclable: '#7AA2FF',
  recyclableSoft: '#16233F',
  nonRecyclable: '#B6C4D4',
  nonRecyclableSoft: '#1D2731',
  garden: '#6EE7A0',
  gardenSoft: '#102A1B',
  special: '#FDBA74',
  specialSoft: '#331C10',
};

export const radius = {
  sm: 10,
  md: 14,
  lg: 20,
  xl: 28,
  pill: 999,
} as const;

export const space = (n: number) => n * 4;

export interface Theme {
  dark: boolean;
  colors: ThemeColors;
  shadow: {
    card: ViewStyle;
    raised: ViewStyle;
    button: ViewStyle;
  };
  type: {
    display: TextStyle;
    title: TextStyle;
    headline: TextStyle;
    body: TextStyle;
    label: TextStyle;
    caption: TextStyle;
    mono: TextStyle;
  };
}

export function makeTheme(isDark: boolean): Theme {
  const colors = isDark ? dark : light;
  const shadow = {
    card: Platform.select<ViewStyle>({
      ios: {
        shadowColor: '#0A1F1A',
        shadowOpacity: isDark ? 0.5 : 0.08,
        shadowRadius: 16,
        shadowOffset: { width: 0, height: 6 },
      },
      android: { elevation: 2 },
      default: {},
    })!,
    raised: Platform.select<ViewStyle>({
      ios: {
        shadowColor: '#0A1F1A',
        shadowOpacity: isDark ? 0.6 : 0.14,
        shadowRadius: 28,
        shadowOffset: { width: 0, height: 14 },
      },
      android: { elevation: 6 },
      default: {},
    })!,
    button: Platform.select<ViewStyle>({
      ios: {
        shadowColor: colors.brand,
        shadowOpacity: 0.28,
        shadowRadius: 14,
        shadowOffset: { width: 0, height: 7 },
      },
      android: { elevation: 3 },
      default: {},
    })!,
  };

  const fontFamily = Platform.select({ ios: 'System', android: 'sans-serif', default: undefined });

  return {
    dark: isDark,
    colors,
    shadow,
    type: {
      display: { fontFamily, fontSize: 38, lineHeight: 42, fontWeight: '800', letterSpacing: -1.4, color: colors.ink },
      title: { fontFamily, fontSize: 25, lineHeight: 30, fontWeight: '800', letterSpacing: -0.6, color: colors.ink },
      headline: { fontFamily, fontSize: 18, lineHeight: 23, fontWeight: '700', letterSpacing: -0.25, color: colors.ink },
      body: { fontFamily, fontSize: 15, lineHeight: 22, fontWeight: '400', color: colors.inkSoft },
      label: { fontFamily, fontSize: 12, lineHeight: 16, fontWeight: '700', letterSpacing: 0.5, color: colors.muted, textTransform: 'uppercase' },
      caption: { fontFamily, fontSize: 12, lineHeight: 17, fontWeight: '500', color: colors.muted },
      mono: { fontFamily: Platform.select({ ios: 'Menlo', android: 'monospace', default: 'monospace' }), fontSize: 11, color: colors.muted },
    },
  };
}

export interface CategoryStyle {
  key: 'recyclable' | 'non-recyclable' | 'garden' | 'special' | 'unknown';
  color: string;
  soft: string;
  en: string;
  zh: string;
  ms: string;
  ta: string;
}

export function categoryStyle(category: string | undefined, colors: ThemeColors): CategoryStyle {
  const raw = String(category || '').toLowerCase();
  if (raw.includes('non') || raw.includes('不可回收')) {
    return {
      key: 'non-recyclable', color: colors.nonRecyclable, soft: colors.nonRecyclableSoft,
      en: 'Non-recyclable', zh: '不可回收物', ms: 'Tidak boleh dikitar', ta: 'மறுசுழற்சி செய்ய முடியாதது',
    };
  }
  if (raw.includes('recycl') || raw.includes('可回收')) {
    return {
      key: 'recyclable', color: colors.recyclable, soft: colors.recyclableSoft,
      en: 'Recyclable', zh: '可回收物', ms: 'Boleh dikitar semula', ta: 'மறுசுழற்சி செய்யக்கூடியது',
    };
  }
  if (raw.includes('garden') || raw.includes('花园')) {
    return {
      key: 'garden', color: colors.garden, soft: colors.gardenSoft,
      en: 'Garden waste', zh: '花园垃圾', ms: 'Sisa taman', ta: 'தோட்டக் கழிவு',
    };
  }
  if (raw.includes('special') || raw.includes('特殊')) {
    return {
      key: 'special', color: colors.special, soft: colors.specialSoft,
      en: 'Special waste', zh: '特殊垃圾', ms: 'Sisa khas', ta: 'சிறப்புக் கழிவு',
    };
  }
  return {
    key: 'unknown', color: colors.brand, soft: colors.brandSoft,
    en: 'Unknown', zh: '未知', ms: 'Tidak diketahui', ta: 'தெரியவில்லை',
  };
}
