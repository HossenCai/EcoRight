import { Platform, StyleSheet, View } from 'react-native';
import { createBottomTabNavigator } from '@react-navigation/bottom-tabs';
import { createNativeStackNavigator } from '@react-navigation/native-stack';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import Ionicons from '@expo/vector-icons/Ionicons';
import { BlurView } from 'expo-blur';
import { useApp } from './state/AppProvider';
import { useT } from './i18n';
import HomeScreen from './screens/HomeScreen';
import ResultScreen from './screens/ResultScreen';
import HistoryScreen from './screens/HistoryScreen';
import HistoryDetailScreen from './screens/HistoryDetailScreen';
import InsightsScreen from './screens/InsightsScreen';
import SettingsScreen from './screens/SettingsScreen';
import type { ClassifyResponse, HistoryItem } from './types';

export type TabParamList = {
  Scan: undefined;
  History: undefined;
  Insights: undefined;
  Settings: undefined;
};

export type RootStackParamList = {
  Tabs: undefined;
  Result: { response: ClassifyResponse; imageUri: string; question: string };
  HistoryDetail: { item: HistoryItem };
};

const Tab = createBottomTabNavigator<TabParamList>();
const Stack = createNativeStackNavigator<RootStackParamList>();

const ICONS: Record<keyof TabParamList, { active: keyof typeof Ionicons.glyphMap; inactive: keyof typeof Ionicons.glyphMap }> = {
  Scan: { active: 'camera', inactive: 'camera-outline' },
  History: { active: 'time', inactive: 'time-outline' },
  Insights: { active: 'stats-chart', inactive: 'stats-chart-outline' },
  Settings: { active: 'settings', inactive: 'settings-outline' },
};

function Tabs() {
  const { theme } = useApp();
  const t = useT();
  const insets = useSafeAreaInsets();

  // A fixed tab bar height must include the Android navigation bar / iOS home
  // indicator inset, otherwise labels are clipped on devices with 3-button nav.
  const tabBarHeight = 60 + insets.bottom;

  return (
    <Tab.Navigator
      screenOptions={({ route }) => ({
        headerShown: false,
        tabBarActiveTintColor: theme.colors.brand,
        tabBarInactiveTintColor: theme.colors.muted,
        tabBarLabelStyle: { fontSize: 11, fontWeight: '700', marginTop: 1 },
        tabBarStyle: {
          position: 'absolute',
          height: tabBarHeight,
          paddingTop: 6,
          paddingBottom: insets.bottom,
          borderTopWidth: StyleSheet.hairlineWidth,
          borderTopColor: theme.colors.line,
          backgroundColor: Platform.OS === 'ios' ? 'transparent' : theme.colors.surface,
          elevation: 0,
        },
        tabBarBackground: () => Platform.OS === 'ios' ? (
          <BlurView
            tint={theme.dark ? 'dark' : 'light'}
            intensity={82}
            style={StyleSheet.absoluteFill}
          >
            <View style={{ flex: 1, backgroundColor: theme.dark ? 'rgba(10,19,17,0.35)' : 'rgba(255,255,255,0.35)' }} />
          </BlurView>
        ) : (
          <View style={{ flex: 1, backgroundColor: theme.colors.surface }} />
        ),
        tabBarIcon: ({ focused, color, size }) => (
          <Ionicons
            name={focused ? ICONS[route.name].active : ICONS[route.name].inactive}
            size={size}
            color={color}
          />
        ),
      })}
    >
      <Tab.Screen name="Scan" component={HomeScreen} options={{ tabBarLabel: t('tabScan') }} />
      <Tab.Screen name="History" component={HistoryScreen} options={{ tabBarLabel: t('tabHistory') }} />
      <Tab.Screen name="Insights" component={InsightsScreen} options={{ tabBarLabel: t('tabInsights') }} />
      <Tab.Screen name="Settings" component={SettingsScreen} options={{ tabBarLabel: t('tabSettings') }} />
    </Tab.Navigator>
  );
}

export function RootNavigator() {
  const { theme } = useApp();

  return (
    <Stack.Navigator
      screenOptions={{
        headerShown: false,
        contentStyle: { backgroundColor: theme.colors.bg },
        animation: Platform.OS === 'ios' ? 'slide_from_right' : 'fade_from_bottom',
      }}
    >
      <Stack.Screen name="Tabs" component={Tabs} />
      <Stack.Screen name="Result" component={ResultScreen} />
      <Stack.Screen name="HistoryDetail" component={HistoryDetailScreen} />
    </Stack.Navigator>
  );
}
