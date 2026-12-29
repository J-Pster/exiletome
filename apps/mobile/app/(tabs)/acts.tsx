import React, { useEffect, useMemo, useState } from 'react';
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
import { computeCampaignStats } from '@/engine/gemAdvisor';
import { CampaignReward } from '@/types/build';

type ActFilter = 'all' | 1 | 2 | 3 | 4 | 5;

function rewardTone(type: CampaignReward['rewardType']): BadgeTone {
  switch (type) {
    case 'passive':
      return 'gold';
    case 'spirit':
      return 'azure';
    case 'resistance':
      return 'plant';
    case 'life-mana':
      return 'crimson';
    default:
      return 'neutral';
  }
}

export default function ActsScreen() {
  const { state, build, toggleReward } = useApp();
  const t = getUiStrings(state.language);

  const [actFilter, setActFilter] = useState<ActFilter>(state.currentAct);

  useEffect(() => {
    setActFilter(state.currentAct);
  }, [state.currentAct]);

  const stats = useMemo(
    () => computeCampaignStats(build, state.checkedRewards),
    [build, state.checkedRewards],
  );

  const visibleRewards = useMemo(
    () =>
      actFilter === 'all'
        ? build.campaignRewards
        : build.campaignRewards.filter((r) => r.act === actFilter),
    [build.campaignRewards, actFilter],
  );

  const visibleBosses = useMemo(
    () =>
      actFilter === 'all'
        ? build.bossTips
        : build.bossTips.filter((b) => b.act === actFilter),
    [build.bossTips, actFilter],
  );

  return (
    <SafeAreaView style={styles.safe} edges={['top']}>
      <AppHeader title={t.acts.title} />
      <ScrollView
        style={styles.scroll}
        contentContainerStyle={styles.content}
        showsVerticalScrollIndicator={false}
      >
        {/* Compact Permanent Rewards Counter Strip */}
        <View style={styles.summaryRow}>
          <View style={styles.statTile}>
            <Text style={styles.statValue}>
              {`${stats.passivePointsEarned}/${stats.passivePointsTotal}`}
            </Text>
            <Text style={styles.statLabel}>{t.acts.passivePoints}</Text>
          </View>
          <View style={styles.statTile}>
            <Text style={[styles.statValue, { color: colors.azure }]}>
              {`${stats.spiritEarned}/${stats.spiritTotal}`}
            </Text>
            <Text style={styles.statLabel}>{t.acts.spiritTotal}</Text>
          </View>
          <View style={styles.statTile}>
            <Text style={[styles.statValue, { color: colors.plant }]}>
              {`${stats.completedRewards}/${stats.totalRewards}`}
            </Text>
            <Text style={styles.statLabel}>{t.acts.rewardsCompleted}</Text>
          </View>
        </View>

        {/* Act Filter Pills */}
        <View style={styles.filterRow}>
          {(['all', 1, 2, 3, 4, 5] as ActFilter[]).map((act) => {
            const active = actFilter === act;
            const label =
              act === 'all'
                ? t.acts.allActs
                : act === 5
                  ? t.acts.interlude
                  : `A${act}`;
            return (
              <Pressable
                key={String(act)}
                accessibilityRole="tab"
                accessibilityState={{ selected: active }}
                onPress={() => {
                  Haptics.selectionAsync().catch(() => {});
                  setActFilter(act);
                }}
                style={[styles.filterPill, active && styles.filterPillActive]}
              >
                <Text style={[styles.filterText, active && styles.filterTextActive]}>
                  {label}
                </Text>
              </Pressable>
            );
          })}
        </View>

        <View style={styles.tipBanner}>
          <Ionicons name="book-outline" size={15} color={colors.gold} />
          <Text style={styles.tipBannerText}>{t.acts.consumeTip}</Text>
        </View>

        <SectionHeader
          title={t.acts.rewardsSection}
          meta={`${visibleRewards.filter((r) => state.checkedRewards[r.id]).length}/${visibleRewards.length}`}
        />

        {visibleRewards.map((reward) => {
          const done = Boolean(state.checkedRewards[reward.id]);
          return (
            <Pressable
              key={reward.id}
              onPress={() => {
                Haptics.selectionAsync().catch(() => {});
                toggleReward(reward.id);
              }}
              style={[styles.card, done && styles.cardDone]}
            >
              <View style={styles.topRow}>
                <View style={styles.badgeGroup}>
                  <Badge label={reward.act === 5 ? t.acts.interlude : `A${reward.act}`} tone="neutral" />
                  <Badge
                    label={resolveText(reward.rewardBadge, state.language)}
                    tone={done ? 'plant' : rewardTone(reward.rewardType)}
                  />
                </View>
                <Ionicons
                  name={done ? 'checkmark-circle' : 'ellipse-outline'}
                  size={22}
                  color={done ? colors.plant : colors.textMuted}
                />
              </View>

              <View style={{ marginTop: spacing.sm }}>
                <DualLabel
                  term={reward.objective}
                  style={[typography.h2, done && styles.textDone]}
                />
                <View style={styles.zoneRow}>
                  <Ionicons name="location" size={13} color={colors.gold} />
                  <DualLabel
                    term={reward.zone}
                    style={styles.zoneText}
                    subtitleStyle={styles.zoneSub}
                  />
                </View>
              </View>

              <Text style={styles.howText}>{resolveText(reward.howToComplete, state.language)}</Text>

              {reward.recommendedChoice ? (
                <View style={styles.recBox}>
                  <Text style={styles.recLabel}>{t.acts.recommended}</Text>
                  <Text style={styles.recText}>
                    {resolveText(reward.recommendedChoice, state.language)}
                  </Text>
                </View>
              ) : null}
            </Pressable>
          );
        })}

        <SectionHeader title={t.acts.bossesSection} />
        {visibleBosses.map((boss) => (
          <View key={boss.id} style={styles.card}>
            <View style={styles.topRow}>
              <View style={{ flex: 1 }}>
                <DualLabel term={boss.bossName} style={typography.h2} />
              </View>
              <Badge label={resolveText(boss.damageType, state.language)} tone="crimson" />
            </View>
            <View style={{ marginTop: spacing.md }}>
              {boss.tips.map((tip, idx) => (
                <View key={idx} style={styles.bulletRow}>
                  <View style={styles.dot} />
                  <Text style={styles.bulletText}>{resolveText(tip, state.language)}</Text>
                </View>
              ))}
            </View>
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

  summaryRow: {
    flexDirection: 'row',
    gap: spacing.sm,
    marginBottom: spacing.md,
  },
  statTile: {
    flex: 1,
    backgroundColor: colors.surface,
    borderRadius: radius.md,
    borderWidth: 1,
    borderColor: colors.border,
    paddingVertical: spacing.md,
    alignItems: 'center',
  },
  statValue: {
    fontSize: 18,
    fontWeight: '700',
    color: colors.gold,
    fontVariant: ['tabular-nums'],
  },
  statLabel: {
    ...typography.micro,
    color: colors.textMuted,
    marginTop: 2,
  },

  filterRow: {
    flexDirection: 'row',
    gap: 6,
    marginBottom: spacing.md,
  },
  filterPill: {
    flex: 1,
    paddingVertical: 8,
    borderRadius: radius.md,
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.border,
    alignItems: 'center',
  },
  filterPillActive: {
    backgroundColor: colors.goldBg,
    borderColor: colors.goldBorder,
  },
  filterText: {
    fontSize: 12,
    fontWeight: '700',
    color: colors.textMuted,
  },
  filterTextActive: {
    color: colors.gold,
  },

  tipBanner: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
    backgroundColor: colors.surfaceElevated,
    borderRadius: radius.md,
    paddingHorizontal: spacing.md,
    paddingVertical: spacing.sm,
  },
  tipBannerText: {
    ...typography.caption,
    color: colors.textSecondary,
    flex: 1,
  },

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
    backgroundColor: '#131612',
  },
  topRow: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    gap: spacing.sm,
  },
  badgeGroup: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 6,
    flex: 1,
  },
  textDone: {
    color: colors.textSecondary,
  },
  zoneRow: {
    flexDirection: 'row',
    alignItems: 'flex-start',
    gap: 6,
    marginTop: 6,
  },
  zoneText: {
    fontSize: 12,
    fontWeight: '600',
    color: colors.gold,
  },
  zoneSub: {
    fontSize: 10,
  },
  howText: {
    ...typography.body,
    color: colors.textSecondary,
    marginTop: spacing.sm,
  },
  recBox: {
    marginTop: spacing.md,
    paddingTop: spacing.sm,
    borderTopWidth: 1,
    borderTopColor: colors.border,
  },
  recLabel: {
    ...typography.micro,
    color: colors.plant,
    textTransform: 'uppercase',
  },
  recText: {
    ...typography.caption,
    color: colors.textPrimary,
    marginTop: 2,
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
    backgroundColor: colors.crimson,
    marginTop: 7,
  },
  bulletText: {
    ...typography.body,
    color: colors.textSecondary,
    flex: 1,
  },
});
