import React from 'react';
import { Tabs } from 'expo-router';
import { Ionicons } from '@expo/vector-icons';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { colors } from '@/theme/tokens';
import { useApp } from '@/store/AppContext';
import { getUiStrings } from '@/i18n';

export default function TabsLayout() {
  const { state } = useApp();
  const t = getUiStrings(state.language);
  const insets = useSafeAreaInsets();

  return (
    <Tabs
      screenOptions={{
        headerShown: false,
        tabBarActiveTintColor: colors.gold,
        tabBarInactiveTintColor: colors.textMuted,
        tabBarStyle: {
          backgroundColor: colors.surface,
          borderTopColor: colors.border,
          borderTopWidth: 1,
          height: 60 + insets.bottom,
          paddingBottom: Math.max(8, insets.bottom),
          paddingTop: 6,
        },
        tabBarLabelStyle: {
          fontSize: 11,
          fontWeight: '600',
        },
      }}
    >
      <Tabs.Screen
        name="index"
        options={{
          title: t.tabs.build,
          tabBarIcon: ({ color, size }) => (
            <Ionicons name="leaf" size={size - 2} color={typeof color === 'string' ? color : colors.gold} />
          ),
        }}
      />
      <Tabs.Screen
        name="gems"
        options={{
          title: t.tabs.gems,
          tabBarIcon: ({ color, size }) => (
            <Ionicons name="diamond" size={size - 2} color={typeof color === 'string' ? color : colors.gold} />
          ),
        }}
      />
      <Tabs.Screen
        name="tree"
        options={{
          title: t.tabs.tree,
          tabBarIcon: ({ color, size }) => (
            <Ionicons name="git-network" size={size - 2} color={typeof color === 'string' ? color : colors.gold} />
          ),
        }}
      />
      <Tabs.Screen
        name="gear"
        options={{
          title: t.tabs.gear,
          tabBarIcon: ({ color, size }) => (
            <Ionicons name="shield-half" size={size - 2} color={typeof color === 'string' ? color : colors.gold} />
          ),
        }}
      />
      <Tabs.Screen
        name="acts"
        options={{
          title: t.tabs.acts,
          tabBarIcon: ({ color, size }) => (
            <Ionicons name="map" size={size - 2} color={typeof color === 'string' ? color : colors.gold} />
          ),
        }}
      />
    </Tabs>
  );
}
