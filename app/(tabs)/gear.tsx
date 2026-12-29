import React from 'react';
import { Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';
import * as Haptics from 'expo-haptics';
import { Ionicons } from '@expo/vector-icons';
import { colors, radius, spacing, typography } from '@/theme/tokens';
import { useApp } from '@/store/AppContext';
import { getUiStrings, resolveText } from '@/i18n';
import { AppHeader } from '@/components/AppHeader';
import { DualLabel } from '@/components/DualLabel';
import { Badge, BadgeTone } from '@/components/Badge';
import { SectionHeader } from '@/components/SectionHeader';
import { OrbGuideItem } from '@/types/build';

function verdictTone(v: OrbGuideItem['verdict']): BadgeTone {
  if (v === 'spend') return 'plant';
  if (v === 'selective') return 'gold';
  return 'crimson';
}

export default function GearScreen() {
  const { state, build, toggleGear } = useApp();
  const t = getUiStrings(state.language);

  return (
    <SafeAreaView style={styles.safe} edges={['top']}>
      <AppHeader title={t.tabs.gear} />
      <ScrollView
        style={styles.scroll}
        contentContainerStyle={styles.content}
        showsVerticalScrollIndicator={false}
      >
        <SectionHeader title={t.gear.gearTitle} />

        {build.gearSlots.map((slot) => {
          const checked = Boolean(state.checkedGear[slot.id]);
          return (
            <Pressable
              key={slot.id}
              onPress={() => {
                Haptics.selectionAsync().catch(() => {});
                toggleGear(slot.id);
              }}
              style={[styles.card, checked && styles.cardChecked]}
            >
              <View style={styles.topRow}>
                <View style={{ flex: 1 }}>
                  <DualLabel term={slot.slot} style={typography.h2} />
                </View>
                <View style={styles.rightRow}>
                  <Badge
                    label={t.gear.priorities[slot.priority]}
                    tone={slot.priority === 'critical' ? 'gold' : 'neutral'}
                  />
                  <Ionicons
                    name={checked ? 'checkmark-circle' : 'ellipse-outline'}
                    size={22}
                    color={checked ? colors.plant : colors.textMuted}
                  />
                </View>
              </View>

              <View style={styles.statList}>
                {slot.targetStats.map((stat, idx) => (
                  <View key={idx} style={styles.bulletRow}>
                    <View style={styles.dot} />
                    <Text style={styles.statText}>{resolveText(stat, state.language)}</Text>
                  </View>
                ))}
              </View>

              <View style={styles.subMetaBox}>
                <Text style={styles.subMetaLabel}>{t.gear.runesLabel}</Text>
                <Text style={styles.subMetaText}>
                  {resolveText(slot.runesTip, state.language)}
                </Text>
                <Text style={[styles.subMetaLabel, { marginTop: 8 }]}>{t.gear.sourceLabel}</Text>
                <Text style={styles.subMetaText}>
                  {resolveText(slot.howToGet, state.language)}
                </Text>
              </View>
            </Pressable>
          );
        })}

        {/* Salvage vs Disenchant */}
        <SectionHeader title={t.gear.salvageTitle} />
        <View style={styles.card}>
          {t.gear.salvageRules.map((rule, idx) => (
            <View key={idx} style={styles.bulletRow}>
              <Ionicons name="hammer" size={14} color={colors.gold} style={{ marginTop: 3 }} />
              <Text style={styles.statText}>{rule}</Text>
            </View>
          ))}
        </View>

        {/* Currency & Orbs */}
        <SectionHeader title={t.gear.orbsTitle} />
        {build.orbGuides.map((orb) => (
          <View key={orb.id} style={styles.card}>
            <View style={styles.topRow}>
              <View style={{ flex: 1 }}>
                <DualLabel term={orb.name} style={typography.h2} />
              </View>
              <Badge label={t.gear.verdicts[orb.verdict]} tone={verdictTone(orb.verdict)} />
            </View>
            <Text style={styles.orbEffect}>{resolveText(orb.effect, state.language)}</Text>
            <Text style={styles.orbRule}>{resolveText(orb.rule, state.language)}</Text>
          </View>
        ))}
      </ScrollView>
    </SafeAreaView>
  );
}

const styles = StyleSheet.create({
  safe: { flex: 1, backgroundColor: colors.bg },
  scroll: { flex: 1 },
  content: { padding: spacing.lg, paddingBottom: spacing.xxl + 12 },

  card: {
    backgroundColor: colors.surface,
    borderRadius: radius.lg,
    borderWidth: 1,
    borderColor: colors.border,
    padding: spacing.lg,
    marginBottom: spacing.md,
  },
  cardChecked: {
    borderColor: colors.plantBorder,
  },
  topRow: {
    flexDirection: 'row',
    alignItems: 'flex-start',
    justifyContent: 'space-between',
    gap: spacing.sm,
  },
  rightRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
  },
  statList: {
    marginTop: spacing.md,
  },
  bulletRow: {
    flexDirection: 'row',
    alignItems: 'flex-start',
    gap: 8,
    marginBottom: 7,
  },
  dot: {
    width: 6,
    height: 6,
    borderRadius: 3,
    backgroundColor: colors.gold,
    marginTop: 7,
  },
  statText: {
    ...typography.body,
    color: colors.textPrimary,
    flex: 1,
  },
  subMetaBox: {
    marginTop: spacing.sm,
    paddingTop: spacing.md,
    borderTopWidth: 1,
    borderTopColor: colors.border,
  },
  subMetaLabel: {
    ...typography.micro,
    color: colors.gold,
    textTransform: 'uppercase',
  },
  subMetaText: {
    ...typography.caption,
    color: colors.textSecondary,
    marginTop: 2,
    lineHeight: 18,
  },

  orbEffect: {
    ...typography.caption,
    color: colors.textMuted,
    marginTop: spacing.sm,
  },
  orbRule: {
    ...typography.body,
    color: colors.textSecondary,
    marginTop: 6,
  },
});
