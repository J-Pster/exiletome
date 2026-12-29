import React from 'react';
import { StyleProp, StyleSheet, Text, TextStyle, View } from 'react-native';
import { colors, typography } from '@/theme/tokens';
import { LocalizedTerm } from '@/types/build';
import { resolveTerm } from '@/i18n';
import { useApp } from '@/store/AppContext';

interface DualLabelProps {
  term: LocalizedTerm;
  style?: StyleProp<TextStyle>;
  subtitleStyle?: StyleProp<TextStyle>;
  numberOfLines?: number;
}

/**
 * Displays a PoE 2 game term in the active language, with the canonical
 * English term rendered cleanly below when another language is active.
 */
export function DualLabel({ term, style, subtitleStyle, numberOfLines }: DualLabelProps) {
  const { state } = useApp();
  const { primary, subtitle } = resolveTerm(term, state.language);

  return (
    <View style={styles.wrap}>
      <Text style={[styles.primary, style]} numberOfLines={numberOfLines}>
        {primary}
      </Text>
      {subtitle ? (
        <Text style={[styles.subtitle, subtitleStyle]} numberOfLines={1}>
          {subtitle}
        </Text>
      ) : null}
    </View>
  );
}

const styles = StyleSheet.create({
  wrap: {
    flexShrink: 1,
  },
  primary: {
    ...typography.h3,
    color: colors.textPrimary,
  },
  subtitle: {
    fontSize: 11,
    fontWeight: '500',
    color: colors.textMuted,
    marginTop: 1,
  },
});
