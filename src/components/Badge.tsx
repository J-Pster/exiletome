import React from 'react';
import { StyleSheet, Text, View } from 'react-native';
import { colors, radius, typography } from '@/theme/tokens';

export type BadgeTone = 'gold' | 'plant' | 'crimson' | 'azure' | 'ember' | 'neutral';

const TONE_MAP: Record<BadgeTone, { bg: string; border: string; text: string }> = {
  gold: { bg: colors.goldBg, border: colors.goldBorder, text: colors.gold },
  plant: { bg: colors.plantBg, border: colors.plantBorder, text: colors.plant },
  crimson: { bg: colors.crimsonBg, border: colors.crimsonBorder, text: colors.crimson },
  azure: { bg: colors.azureBg, border: colors.azureBorder, text: colors.azure },
  ember: { bg: colors.emberBg, border: colors.emberBorder, text: colors.ember },
  neutral: { bg: colors.surfaceElevated, border: colors.border, text: colors.textSecondary },
};

interface BadgeProps {
  label: string;
  tone?: BadgeTone;
}

export function Badge({ label, tone = 'neutral' }: BadgeProps) {
  const palette = TONE_MAP[tone];
  return (
    <View
      style={[
        styles.badge,
        { backgroundColor: palette.bg, borderColor: palette.border },
      ]}
    >
      <Text style={[styles.text, { color: palette.text }]} numberOfLines={1}>
        {label}
      </Text>
    </View>
  );
}

const styles = StyleSheet.create({
  badge: {
    paddingHorizontal: 8,
    paddingVertical: 3,
    borderRadius: radius.sm,
    borderWidth: 1,
    alignSelf: 'flex-start',
    flexShrink: 1,
  },
  text: {
    ...typography.micro,
  },
});
