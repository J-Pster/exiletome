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

const ATTR_TONES: Record<'str' | 'dex' | 'int', BadgeTone> = {
  str: 'crimson',
  dex: 'plant',
  int: 'azure',
};

export default function TreeScreen() {
  const { state, build, toggleAscendancy } = useApp();
  const t = getUiStrings(state.language);

  const completedAsc = build.ascendancySteps.filter(
    (s) => state.checkedAscendancy[s.id],
  ).length;

  return (
    <SafeAreaView style={styles.safe} edges={['top']}>
      <AppHeader title={t.tabs.tree} />
      <ScrollView
        style={styles.scroll}
        contentContainerStyle={styles.content}
        showsVerticalScrollIndicator={false}
      >
        <SectionHeader
          title={t.tree.ascendancyTitle}
          meta={`${completedAsc * 2}/8 ${t.tree.pointsLabel}`}
        />

        {build.ascendancySteps.map((step) => {
          const done = Boolean(state.checkedAscendancy[step.id]);
          return (
            <Pressable
              key={step.id}
              onPress={() => {
                Haptics.selectionAsync().catch(() => {});
                toggleAscendancy(step.id);
              }}
              style={[styles.card, done && styles.cardDone]}
            >
              <View style={styles.topRow}>
                <View style={styles.orderBadge}>
                  <Text style={styles.orderText}>
                    {`${t.tree.trialLabel} ${step.trialNumber}`}
                  </Text>
                </View>
                <View style={styles.rightMeta}>
                  <Badge
                    label={`${step.pointsTotal} ${t.tree.pointsLabel}`}
                    tone={done ? 'plant' : 'gold'}
                  />
                  <Ionicons
                    name={done ? 'checkmark-circle' : 'ellipse-outline'}
                    size={22}
                    color={done ? colors.plant : colors.textMuted}
                  />
                </View>
              </View>

              <View style={{ marginTop: spacing.sm }}>
                <DualLabel term={step.name} style={typography.h1} />
                <Text style={styles.whenText}>{resolveText(step.when, state.language)}</Text>
              </View>

              <Text style={styles.effectText}>{resolveText(step.effect, state.language)}</Text>
              <Text style={styles.minorText}>{resolveText(step.minorNode, state.language)}</Text>
              <View style={styles.whyBox}>
                <Text style={styles.whyText}>{resolveText(step.why, state.language)}</Text>
              </View>
            </Pressable>
          );
        })}

        <View style={styles.infoNote}>
          <Ionicons name="information-circle" size={16} color={colors.gold} />
          <Text style={styles.infoNoteText}>{t.tree.respecNote}</Text>
        </View>

        {/* Attributes */}
        <SectionHeader title={t.tree.attributesTitle} />
        {build.attributeRules.map((attr) => (
          <View key={attr.key} style={styles.card}>
            <View style={styles.topRow}>
              <DualLabel term={attr.name} style={typography.h2} />
              <Badge
                label={t.tree.priorityBadges[attr.buildPriority]}
                tone={ATTR_TONES[attr.key]}
              />
            </View>
            <Text style={styles.attrBonus}>{resolveText(attr.perPoint, state.language)}</Text>
            <Text style={styles.bodyText}>{resolveText(attr.usedFor, state.language)}</Text>
            <Text style={styles.adviceText}>{resolveText(attr.advice, state.language)}</Text>
          </View>
        ))}

        {/* Passive Tree Priorities */}
        <SectionHeader title={t.tree.passivesTitle} />
        {build.passiveMilestones.map((milestone) => (
          <View key={milestone.id} style={styles.card}>
            <Text style={styles.milestoneTitle}>
              {resolveText(milestone.title, state.language)}
            </Text>
            <View style={styles.searchHint}>
              <Ionicons name="search" size={13} color={colors.gold} />
              <Text style={styles.searchHintText}>
                {`${t.tree.searchInTree}: ${resolveText(milestone.searchKeywords, state.language)}`}
              </Text>
            </View>
            {milestone.priorities.map((p, idx) => (
              <View key={idx} style={styles.bulletRow}>
                <View style={styles.dot} />
                <Text style={styles.bulletText}>{resolveText(p, state.language)}</Text>
              </View>
            ))}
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
  cardDone: {
    borderColor: colors.plantBorder,
  },
  topRow: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    gap: spacing.sm,
  },
  orderBadge: {
    paddingHorizontal: 8,
    paddingVertical: 3,
    borderRadius: radius.sm,
    backgroundColor: colors.surfaceElevated,
  },
  orderText: {
    ...typography.micro,
    color: colors.textSecondary,
    textTransform: 'uppercase',
  },
  rightMeta: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
  },
  whenText: {
    ...typography.caption,
    color: colors.gold,
    marginTop: 4,
  },
  effectText: {
    ...typography.body,
    color: colors.textPrimary,
    marginTop: spacing.md,
  },
  minorText: {
    ...typography.caption,
    color: colors.textMuted,
    marginTop: 6,
  },
  whyBox: {
    marginTop: spacing.md,
    paddingTop: spacing.sm,
    borderTopWidth: 1,
    borderTopColor: colors.border,
  },
  whyText: {
    ...typography.caption,
    color: colors.plant,
    lineHeight: 18,
  },

  infoNote: {
    flexDirection: 'row',
    alignItems: 'flex-start',
    gap: 8,
    backgroundColor: colors.goldBg,
    borderRadius: radius.md,
    borderWidth: 1,
    borderColor: colors.goldBorder,
    padding: spacing.md,
  },
  infoNoteText: {
    ...typography.caption,
    color: colors.textPrimary,
    flex: 1,
    lineHeight: 18,
  },

  attrBonus: {
    fontSize: 14,
    fontWeight: '700',
    color: colors.gold,
    marginTop: spacing.sm,
  },
  bodyText: {
    ...typography.body,
    color: colors.textSecondary,
    marginTop: 4,
  },
  adviceText: {
    ...typography.caption,
    color: colors.textMuted,
    marginTop: 8,
  },

  milestoneTitle: {
    ...typography.h2,
    color: colors.textPrimary,
  },
  searchHint: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 6,
    backgroundColor: colors.surfaceElevated,
    borderRadius: radius.sm,
    paddingHorizontal: 10,
    paddingVertical: 6,
    marginTop: spacing.sm,
    marginBottom: spacing.md,
  },
  searchHintText: {
    ...typography.caption,
    color: colors.gold,
    flex: 1,
  },
  bulletRow: {
    flexDirection: 'row',
    alignItems: 'flex-start',
    gap: 8,
    marginBottom: 8,
  },
  dot: {
    width: 6,
    height: 6,
    borderRadius: 3,
    backgroundColor: colors.plant,
    marginTop: 7,
  },
  bulletText: {
    ...typography.body,
    color: colors.textSecondary,
    flex: 1,
  },
});
