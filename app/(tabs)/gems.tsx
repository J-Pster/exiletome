import React, { useMemo, useState } from 'react';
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
import { GemCategory } from '@/types/build';
import { getGemRecommendation, RecommendationAction } from '@/engine/gemAdvisor';

const SKILL_TIERS = Array.from({ length: 20 }, (_, i) => i + 1);
const SUPPORT_TIERS = [1, 2, 3, 4, 5];
const SPIRIT_TIERS = Array.from({ length: 17 }, (_, i) => i + 4);

const ROMAN: Record<number, string> = {
  1: 'I',
  2: 'II',
  3: 'III',
  4: 'IV',
  5: 'V',
};

function actionTone(action: RecommendationAction): BadgeTone {
  switch (action) {
    case 'CUT_NEW':
      return 'gold';
    case 'UPGRADE_CORE':
      return 'plant';
    case 'UPGRADE_SECONDARY':
      return 'azure';
    default:
      return 'neutral';
  }
}

export default function GemsScreen() {
  const { state, build, setSkillLevel, toggleSupport } = useApp();
  const t = getUiStrings(state.language);

  const [category, setCategory] = useState<GemCategory>('skill');
  const [selectedTier, setSelectedTier] = useState<number>(7);

  const tiers =
    category === 'skill'
      ? SKILL_TIERS
      : category === 'support'
        ? SUPPORT_TIERS
        : SPIRIT_TIERS;

  const handleCategoryChange = (next: GemCategory) => {
    Haptics.selectionAsync().catch(() => {});
    setCategory(next);
    if (next === 'skill') setSelectedTier(7);
    if (next === 'support') setSelectedTier(2);
    if (next === 'spirit') setSelectedTier(4);
  };

  const advice = useMemo(
    () =>
      getGemRecommendation(
        build,
        category,
        selectedTier,
        state.ownedSkillLevels,
        state.ownedSupports,
      ),
    [build, category, selectedTier, state.ownedSkillLevels, state.ownedSupports],
  );

  const catalogSupports = useMemo(
    () =>
      category === 'support'
        ? build.supports.filter((s) => s.tier === selectedTier)
        : [],
    [build.supports, category, selectedTier],
  );

  const catalogSkills = useMemo(
    () =>
      category !== 'support'
        ? build.skills.filter(
            (s) => s.category === category && s.unlockTier <= selectedTier,
          )
        : [],
    [build.skills, category, selectedTier],
  );

  const skillMap = useMemo(
    () => new Map(build.skills.map((s) => [s.id, s])),
    [build.skills],
  );

  const handleApplyRecommendation = () => {
    Haptics.notificationAsync(Haptics.NotificationFeedbackType.Success).catch(() => {});
    if (advice.support) {
      toggleSupport(advice.support.id);
    } else if (advice.skill && advice.targetLevel) {
      setSkillLevel(advice.skill.id, advice.targetLevel);
    }
  };

  return (
    <SafeAreaView style={styles.safe} edges={['top']}>
      <AppHeader title={t.gems.title} />
      <ScrollView
        style={styles.scroll}
        contentContainerStyle={styles.content}
        showsVerticalScrollIndicator={false}
      >
        <Text style={styles.intro}>{t.gems.subtitle}</Text>

        {/* Category Segmented Picker */}
        <View style={styles.segmentRow}>
          {(['skill', 'support', 'spirit'] as GemCategory[]).map((cat) => {
            const active = category === cat;
            return (
              <Pressable
                key={cat}
                onPress={() => handleCategoryChange(cat)}
                style={[styles.segmentBtn, active && styles.segmentBtnActive]}
              >
                <Text style={[styles.segmentText, active && styles.segmentTextActive]}>
                  {t.gems.categories[cat]}
                </Text>
              </Pressable>
            );
          })}
        </View>

        {/* Interactive Tier Dial */}
        <Text style={styles.tierLabel}>{t.gems.tierLabel}</Text>
        <ScrollView
          horizontal
          showsHorizontalScrollIndicator={false}
          contentContainerStyle={styles.tierScroll}
        >
          {tiers.map((tier) => {
            const active = selectedTier === tier;
            const display = category === 'support' ? `Tier ${ROMAN[tier]}` : `${tier}`;
            return (
              <Pressable
                key={tier}
                onPress={() => {
                  Haptics.selectionAsync().catch(() => {});
                  setSelectedTier(tier);
                }}
                style={[styles.tierPill, active && styles.tierPillActive]}
              >
                <Text style={[styles.tierPillText, active && styles.tierPillTextActive]}>
                  {display}
                </Text>
              </Pressable>
            );
          })}
        </ScrollView>

        {/* Signature Oracle Recommendation Card */}
        <View style={styles.oracleCard}>
          <View style={styles.oracleTop}>
            <View style={styles.oracleHeaderRow}>
              <Ionicons name="sparkles" size={16} color={colors.gold} />
              <Text style={styles.oracleHeaderText}>{t.gems.recommendationHeader}</Text>
            </View>
            <Badge
              label={t.gems.actionBadges[advice.action]}
              tone={actionTone(advice.action)}
            />
          </View>

          {advice.skill ? (
            <View style={styles.oracleMain}>
              <DualLabel term={advice.skill.name} style={typography.hero} />
              {advice.currentLevel && advice.targetLevel ? (
                <Text style={styles.upgradeDelta}>
                  {`${t.header.level} ${advice.currentLevel}  ->  ${t.header.level} ${advice.targetLevel}`}
                </Text>
              ) : null}
              <Text style={styles.oracleReason}>{resolveText(advice.reason, state.language)}</Text>
              <Text style={styles.reqLine}>
                {`${t.gems.requirements}: ${resolveText(advice.skill.reqNote, state.language)}`}
              </Text>
              <Pressable onPress={handleApplyRecommendation} style={styles.applyBtn}>
                <Ionicons name="checkmark-circle" size={18} color={colors.bg} />
                <Text style={styles.applyBtnText}>{t.gems.markOwned}</Text>
              </Pressable>
            </View>
          ) : advice.support ? (
            <View style={styles.oracleMain}>
              <DualLabel term={advice.support.name} style={typography.hero} />
              {advice.targetSkillNames && advice.targetSkillNames.length > 0 ? (
                <View style={styles.linkRow}>
                  <Text style={styles.linkLabel}>{t.gems.forSkill}:</Text>
                  {advice.targetSkillNames.map((sk) => (
                    <Badge
                      key={sk.id}
                      label={state.language === 'en' ? sk.name.en : sk.name.pt}
                      tone="plant"
                    />
                  ))}
                </View>
              ) : null}
              <Text style={styles.oracleReason}>
                {resolveText(advice.support.summary, state.language)}
              </Text>
              {advice.support.caution ? (
                <View style={styles.cautionBox}>
                  <Ionicons name="warning" size={14} color={colors.crimson} />
                  <Text style={styles.cautionText}>
                    {resolveText(advice.support.caution, state.language)}
                  </Text>
                </View>
              ) : null}
              <Pressable onPress={handleApplyRecommendation} style={styles.applyBtn}>
                <Ionicons name="checkmark-circle" size={18} color={colors.bg} />
                <Text style={styles.applyBtnText}>{t.gems.markOwned}</Text>
              </Pressable>
            </View>
          ) : (
            <View style={styles.oracleMain}>
              <Text style={styles.oracleReason}>{resolveText(advice.reason, state.language)}</Text>
            </View>
          )}
        </View>

        {/* Full Catalog for Selected Tier */}
        <SectionHeader
          title={t.gems.tierCatalog}
          meta={
            category === 'support'
              ? `Tier ${ROMAN[selectedTier]}`
              : `<= ${t.header.level} ${selectedTier}`
          }
        />

        {category === 'support' ? (
          catalogSupports.length === 0 ? (
            <View style={styles.emptyCard}>
              <Text style={styles.emptyText}>{t.gems.noGemsAtTier}</Text>
            </View>
          ) : (
            catalogSupports.map((sup) => {
              const owned = Boolean(state.ownedSupports[sup.id]);
              return (
                <Pressable
                  key={sup.id}
                  onPress={() => {
                    Haptics.selectionAsync().catch(() => {});
                    toggleSupport(sup.id);
                  }}
                  style={[styles.itemCard, owned && styles.itemCardOwned]}
                >
                  <View style={styles.itemTop}>
                    <View style={{ flex: 1 }}>
                      <DualLabel term={sup.name} style={typography.h2} />
                    </View>
                    <View style={styles.itemBadges}>
                      <Badge
                        label={owned ? t.gems.ownedBadge : `T${sup.tier}`}
                        tone={owned ? 'plant' : 'gold'}
                      />
                      <Ionicons
                        name={owned ? 'checkmark-circle' : 'ellipse-outline'}
                        size={20}
                        color={owned ? colors.plant : colors.textMuted}
                      />
                    </View>
                  </View>

                  <Text style={styles.itemDesc}>{resolveText(sup.summary, state.language)}</Text>

                  <View style={styles.linkRow}>
                    <Text style={styles.linkLabel}>{t.gems.forSkill}:</Text>
                    {sup.targetSkillIds.map((id) => {
                      const sk = skillMap.get(id);
                      if (!sk) return null;
                      return (
                        <Badge
                          key={id}
                          label={state.language === 'en' ? sk.name.en : sk.name.pt}
                          tone="neutral"
                        />
                      );
                    })}
                  </View>

                  {sup.caution ? (
                    <View style={styles.cautionBox}>
                      <Ionicons name="warning" size={14} color={colors.crimson} />
                      <Text style={styles.cautionText}>
                        {resolveText(sup.caution, state.language)}
                      </Text>
                    </View>
                  ) : null}
                </Pressable>
              );
            })
          )
        ) : (
          catalogSkills.map((sk) => {
            const currentLvl = state.ownedSkillLevels[sk.id] ?? 0;
            const atOrAbove = currentLvl >= selectedTier;
            const isExact = currentLvl === selectedTier;
            return (
              <Pressable
                key={sk.id}
                accessibilityRole="button"
                accessibilityState={{ selected: atOrAbove }}
                onPress={() => {
                  Haptics.selectionAsync().catch(() => {});
                  // Never silently wipe a higher-level skill when viewing a lower tier
                  if (currentLvl > selectedTier) return;
                  setSkillLevel(sk.id, isExact ? 0 : selectedTier);
                }}
                style={({ pressed }) => [
                  styles.itemCard,
                  atOrAbove && styles.itemCardOwned,
                  pressed && !atOrAbove && styles.itemCardPressed,
                ]}
              >
                <View style={styles.itemTop}>
                  <View style={{ flex: 1 }}>
                    <DualLabel term={sk.name} style={typography.h2} />
                  </View>
                  <View style={styles.itemBadges}>
                    <Badge
                      label={
                        currentLvl > 0
                          ? `${t.header.level} ${currentLvl}`
                          : `Tier ${sk.unlockTier}`
                      }
                      tone={atOrAbove ? 'plant' : 'gold'}
                    />
                    <Ionicons
                      name={atOrAbove ? 'checkmark-circle' : 'arrow-up-circle-outline'}
                      size={20}
                      color={atOrAbove ? colors.plant : colors.gold}
                    />
                  </View>
                </View>

                <Text style={styles.itemDesc}>{resolveText(sk.description, state.language)}</Text>
                <Text style={styles.reqLine}>{resolveText(sk.reqNote, state.language)}</Text>
              </Pressable>
            );
          })
        )}

        <Text style={styles.footerNote}>{t.gems.verifiedNote}</Text>
      </ScrollView>
    </SafeAreaView>
  );
}

const styles = StyleSheet.create({
  safe: { flex: 1, backgroundColor: colors.bg },
  scroll: { flex: 1 },
  content: { padding: spacing.lg, paddingBottom: spacing.xxl + 12 },

  intro: {
    ...typography.body,
    color: colors.textSecondary,
    marginBottom: spacing.md,
  },
  segmentRow: {
    flexDirection: 'row',
    gap: spacing.sm,
    marginBottom: spacing.lg,
  },
  segmentBtn: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
    paddingVertical: 10,
    borderRadius: radius.md,
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.border,
  },
  segmentBtnActive: {
    backgroundColor: colors.goldBg,
    borderColor: colors.goldBorder,
  },
  segmentText: {
    fontSize: 13,
    fontWeight: '700',
    color: colors.textMuted,
  },
  segmentTextActive: {
    color: colors.gold,
  },

  tierLabel: {
    ...typography.micro,
    color: colors.textMuted,
    textTransform: 'uppercase',
    marginBottom: spacing.sm,
  },
  tierScroll: {
    gap: 8,
    paddingBottom: spacing.md,
  },
  tierPill: {
    minWidth: 48,
    paddingHorizontal: 14,
    height: 40,
    borderRadius: radius.md,
    backgroundColor: colors.surface,
    borderWidth: 1,
    borderColor: colors.border,
    alignItems: 'center',
    justifyContent: 'center',
  },
  tierPillActive: {
    backgroundColor: colors.gold,
    borderColor: colors.gold,
  },
  tierPillText: {
    fontSize: 14,
    fontWeight: '700',
    color: colors.textSecondary,
    fontVariant: ['tabular-nums'],
  },
  tierPillTextActive: {
    color: colors.bg,
  },

  oracleCard: {
    backgroundColor: colors.surface,
    borderRadius: radius.lg,
    borderWidth: 1,
    borderColor: colors.goldBorder,
    padding: spacing.lg,
    marginTop: spacing.xs,
  },
  oracleTop: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    gap: spacing.sm,
  },
  oracleHeaderRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 6,
  },
  oracleHeaderText: {
    ...typography.micro,
    color: colors.gold,
    textTransform: 'uppercase',
  },
  oracleMain: {
    marginTop: spacing.md,
  },
  upgradeDelta: {
    fontSize: 14,
    fontWeight: '700',
    color: colors.plant,
    marginTop: 6,
    fontVariant: ['tabular-nums'],
  },
  oracleReason: {
    ...typography.body,
    color: colors.textSecondary,
    marginTop: spacing.sm,
  },
  reqLine: {
    ...typography.caption,
    color: colors.textMuted,
    marginTop: 8,
  },
  applyBtn: {
    marginTop: spacing.md,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 8,
    backgroundColor: colors.gold,
    borderRadius: radius.md,
    paddingVertical: 11,
  },
  applyBtnText: {
    fontSize: 14,
    fontWeight: '700',
    color: colors.bg,
  },

  linkRow: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    alignItems: 'center',
    gap: 6,
    marginTop: spacing.sm,
  },
  linkLabel: {
    ...typography.caption,
    color: colors.textMuted,
  },
  cautionBox: {
    flexDirection: 'row',
    alignItems: 'flex-start',
    gap: 6,
    backgroundColor: colors.crimsonBg,
    borderRadius: radius.sm,
    borderWidth: 1,
    borderColor: colors.crimsonBorder,
    padding: spacing.sm,
    marginTop: spacing.sm,
  },
  cautionText: {
    ...typography.caption,
    color: colors.crimson,
    flex: 1,
  },

  itemCard: {
    backgroundColor: colors.surface,
    borderRadius: radius.lg,
    borderWidth: 1,
    borderColor: colors.border,
    padding: spacing.lg,
    marginBottom: spacing.md,
  },
  itemCardOwned: {
    borderColor: colors.plantBorder,
  },
  itemCardPressed: {
    backgroundColor: colors.surfacePressed,
  },
  itemTop: {
    flexDirection: 'row',
    alignItems: 'flex-start',
    justifyContent: 'space-between',
    gap: spacing.sm,
  },
  itemBadges: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
  },
  itemDesc: {
    ...typography.body,
    color: colors.textSecondary,
    marginTop: spacing.sm,
  },
  emptyCard: {
    backgroundColor: colors.surface,
    borderRadius: radius.md,
    borderWidth: 1,
    borderColor: colors.border,
    padding: spacing.lg,
  },
  emptyText: {
    ...typography.body,
    color: colors.textMuted,
  },
  footerNote: {
    ...typography.caption,
    color: colors.textMuted,
    textAlign: 'center',
    marginTop: spacing.md,
  },
});
