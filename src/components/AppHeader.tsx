import React from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';
import * as Haptics from 'expo-haptics';
import { Ionicons } from '@expo/vector-icons';
import { colors, radius, spacing, typography } from '@/theme/tokens';
import { useApp } from '@/store/AppContext';
import { resolveTerm } from '@/i18n';

interface AppHeaderProps {
  title?: string;
}

export function AppHeader({ title }: AppHeaderProps) {
  const { state, build, setLanguage } = useApp();
  const buildName = resolveTerm(build.name, state.language);

  const handleLang = (lang: 'en' | 'pt-BR') => {
    if (state.language === lang) return;
    Haptics.selectionAsync().catch(() => {});
    setLanguage(lang);
  };

  return (
    <View style={styles.container}>
      <View style={styles.left}>
        <View style={styles.brandRow}>
          <Ionicons name="book" size={16} color={colors.gold} />
          <Text style={styles.brand}>ExileTome</Text>
        </View>
        <Text style={styles.subtitle} numberOfLines={1}>
          {title ?? buildName.primary}
        </Text>
      </View>

      <View style={styles.langSwitch} accessibilityRole="tablist">
        <Pressable
          onPress={() => handleLang('en')}
          hitSlop={8}
          style={[styles.langBtn, state.language === 'en' && styles.langBtnActive]}
          accessibilityRole="tab"
          accessibilityState={{ selected: state.language === 'en' }}
        >
          <Text style={[styles.langText, state.language === 'en' && styles.langTextActive]}>
            EN
          </Text>
        </Pressable>
        <Pressable
          onPress={() => handleLang('pt-BR')}
          hitSlop={8}
          style={[styles.langBtn, state.language === 'pt-BR' && styles.langBtnActive]}
          accessibilityRole="tab"
          accessibilityState={{ selected: state.language === 'pt-BR' }}
        >
          <Text style={[styles.langText, state.language === 'pt-BR' && styles.langTextActive]}>
            PT
          </Text>
        </Pressable>
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  container: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    paddingHorizontal: spacing.lg,
    paddingVertical: spacing.md,
    borderBottomWidth: 1,
    borderBottomColor: colors.border,
    backgroundColor: colors.bg,
  },
  left: {
    flex: 1,
    marginRight: spacing.md,
  },
  brandRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 6,
  },
  brand: {
    fontSize: 13,
    fontWeight: '700',
    letterSpacing: 0.8,
    textTransform: 'uppercase',
    color: colors.gold,
  },
  subtitle: {
    ...typography.h2,
    color: colors.textPrimary,
    marginTop: 2,
  },
  langSwitch: {
    flexDirection: 'row',
    backgroundColor: colors.surface,
    borderRadius: radius.pill,
    borderWidth: 1,
    borderColor: colors.border,
    padding: 2,
  },
  langBtn: {
    paddingHorizontal: 10,
    paddingVertical: 5,
    borderRadius: radius.pill,
  },
  langBtnActive: {
    backgroundColor: colors.goldBg,
  },
  langText: {
    fontSize: 12,
    fontWeight: '700',
    color: colors.textMuted,
  },
  langTextActive: {
    color: colors.gold,
  },
});
