import React, { useEffect, useMemo, useState } from 'react';
import {
  Alert,
  Linking,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  View,
} from 'react-native';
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
import { BuildPhaseId, SkillGemItem } from '@/types/build';

const PHASES: BuildPhaseId[] = ['act1-2', 'act3-4', 'endgame'];
const ACTS: (1 | 2 | 3 | 4 | 5)[] = [1, 2, 3, 4, 5];

function roleTone(role: SkillGemItem['role']): BadgeTone {
  switch (role) {
    case 'clear':
      return 'plant';
    case 'boss':
      return 'ember';
    case 'synergy':
      return 'azure';
    case 'curse':
      return 'crimson';
    case 'spirit':
      return 'gold';
    default:
      return 'neutral';
  }
}

export default function BuildScreen() {
  const {
    state,
    build,
    setCharacterLevel,
    setCurrentAct,
    setSkillLevel,
    toggleSupport,
    resetProgress,
  } = useApp();
  const t = getUiStrings(state.language);

  const defaultPhase: BuildPhaseId =
    state.currentAct <= 2 ? 'act1-2' : state.currentAct <= 4 ? 'act3-4' : 'endgame';
  const [selectedPhase, setSelectedPhase] = useState<BuildPhaseId>(defaultPhase);
  const [rotationTab, setRotationTab] = useState<'clear' | 'boss'>('clear');

  useEffect(() => {
    setSelectedPhase(defaultPhase);
  }, [defaultPhase]);

  const phaseSkills = useMemo(
    () => build.skills.filter((s) => s.phases.includes(selectedPhase)),
    [build.skills, selectedPhase],
  );

  const activeRotation = useMemo(
    () => build.rotations.find((r) => r.id === rotationTab) ?? build.rotations[0],
    [build.rotations, rotationTab],
  );

  const supportMap = useMemo(() => {
    const map = new Map(build.supports.map((s) => [s.id, s]));
    return map;
  }, [build.supports]);

  const skillMap = useMemo(() => {
    const map = new Map(build.skills.map((s) => [s.id, s]));
    return map;
  }, [build.skills]);

  const handleReset = () => {
    Alert.alert(t.build.resetConfirmTitle, t.build.resetConfirmBody, [
      { text: t.build.cancel, style: 'cancel' },
      {
        text: t.build.confirm,
        style: 'destructive',
        onPress: () => {
          Haptics.notificationAsync(Haptics.NotificationFeedbackType.Warning).catch(() => {});
          resetProgress();
        },
      },
    ]);
  };

  return (
    <SafeAreaView style={styles.safe} edges={['top']}>
      <AppHeader />
      <ScrollView
        style={styles.scroll}
        contentContainerStyle={styles.content}
        showsVerticalScrollIndicator={false}
      >
        {/* Build Hero Card */}
        <View style={styles.heroCard}>
          <View style={styles.heroTopRow}>
            <View style={{ flex: 1 }}>
              <DualLabel term={build.name} style={typography.hero} />
              <Text style={styles.archetype}>{resolveText(build.archetype, state.language)}</Text>
            </View>
            <Badge label={build.patchTag} tone="gold" />
          </View>

          <Text style={styles.summary}>{resolveText(build.summary, state.language)}</Text>

          {/* Character Level & Act Controls */}
          <View style={styles.trackerRow}>
            <View style={styles.stepperBox}>
              <Text style={styles.trackerLabel}>{t.build.levelLabel}</Text>
              <View style={styles.stepperControls}>
                <Pressable
                  onPress={() => {
                    Haptics.selectionAsync().catch(() => {});
                    setCharacterLevel(state.characterLevel - 1);
                  }}
                  hitSlop={8}
                  style={styles.stepBtn}
                  accessibilityRole="button"
                  accessibilityLabel={t.build.decreaseLevel}
                >
                  <Ionicons name="remove" size={16} color={colors.textPrimary} />
                </Pressable>
                <Text style={styles.levelValue}>{state.characterLevel}</Text>
                <Pressable
                  onPress={() => {
                    Haptics.selectionAsync().catch(() => {});
                    setCharacterLevel(state.characterLevel + 1);
                  }}
                  hitSlop={8}
                  style={styles.stepBtn}
                  accessibilityRole="button"
                  accessibilityLabel={t.build.increaseLevel}
                >
                  <Ionicons name="add" size={16} color={colors.textPrimary} />
                </Pressable>
              </View>
            </View>

            <View style={styles.actBox}>
              <Text style={styles.trackerLabel}>{t.build.actLabel}</Text>
              <View style={styles.actPills}>
                {ACTS.map((act) => {
                  const selected = state.currentAct === act;
                  return (
                    <Pressable
                      key={act}
                      onPress={() => {
                        Haptics.selectionAsync().catch(() => {});
                        setCurrentAct(act);
                        setSelectedPhase(act <= 2 ? 'act1-2' : act <= 4 ? 'act3-4' : 'endgame');
                      }}
                      style={[styles.actPill, selected && styles.actPillActive]}
                    >
                      <Text style={[styles.actPillText, selected && styles.actPillTextActive]}>
                        {act === 5 ? 'EG' : `A${act}`}
                      </Text>
                    </Pressable>
                  );
                })}
              </View>
            </View>
          </View>
        </View>

        {/* Combat Rotation */}
        <SectionHeader title={t.build.rotationTitle} />
        <View style={styles.segmentRow}>
          {build.rotations.map((rot) => {
            const active = rot.id === rotationTab;
            return (
              <Pressable
                key={rot.id}
                onPress={() => {
                  Haptics.selectionAsync().catch(() => {});
                  setRotationTab(rot.id);
                }}
                style={[styles.segmentBtn, active && styles.segmentBtnActive]}
              >
                <Ionicons
                  name={rot.id === 'clear' ? 'flash' : 'skull'}
                  size={14}
                  color={active ? colors.gold : colors.textMuted}
                />
                <Text style={[styles.segmentText, active && styles.segmentTextActive]}>
                  {resolveText(rot.title, state.language)}
                </Text>
              </Pressable>
            );
          })}
        </View>

        <View style={styles.card}>
          <Text style={styles.cardSub}>{resolveText(activeRotation.subtitle, state.language)}</Text>
          {activeRotation.steps.map((step) => {
            const sk = skillMap.get(step.skillId);
            return (
              <View key={step.order} style={styles.rotStep}>
                <View style={styles.stepNumCircle}>
                  <Text style={styles.stepNumText}>{step.order}</Text>
                </View>
                <View style={{ flex: 1 }}>
                  {sk ? <DualLabel term={sk.name} style={typography.h3} /> : null}
                  <Text style={styles.rotAction}>{resolveText(step.action, state.language)}</Text>
                </View>
              </View>
            );
          })}
        </View>

        {/* Active Skill Links */}
        <SectionHeader title={t.build.skillsTitle} meta={t.build.tapToTrack} />
        <View style={styles.segmentRow}>
          {PHASES.map((phase) => {
            const active = selectedPhase === phase;
            return (
              <Pressable
                key={phase}
                onPress={() => {
                  Haptics.selectionAsync().catch(() => {});
                  setSelectedPhase(phase);
                }}
                style={[styles.segmentBtn, active && styles.segmentBtnActive]}
              >
                <Text style={[styles.segmentText, active && styles.segmentTextActive]}>
                  {t.build.phaseFilter[phase]}
                </Text>
              </Pressable>
            );
          })}
        </View>

        {phaseSkills.map((skill) => {
          const currentLvl = state.ownedSkillLevels[skill.id] ?? 0;
          const isOwned = currentLvl > 0;
          return (
            <View key={skill.id} style={styles.skillCard}>
              <View style={styles.skillHeader}>
                <View style={{ flex: 1, marginRight: spacing.sm }}>
                  <DualLabel term={skill.name} style={typography.h2} />
                  <View style={styles.metaBadges}>
                    <Badge
                      label={t.build.roleLabels[skill.role]}
                      tone={roleTone(skill.role)}
                    />
                    <Badge
                      label={`${t.build.weaponSet} ${skill.weaponSet}`}
                      tone="neutral"
                    />
                    {skill.spiritCost ? (
                      <Badge label={`${skill.spiritCost} ${t.build.spiritUnit}`} tone="gold" />
                    ) : null}
                  </View>
                </View>

                <View style={styles.skillLvlControl}>
                  <Pressable
                    onPress={() => {
                      Haptics.selectionAsync().catch(() => {});
                      setSkillLevel(skill.id, Math.max(0, currentLvl - 1));
                    }}
                    hitSlop={8}
                    accessibilityRole="button"
                    style={styles.miniStepBtn}
                  >
                    <Ionicons name="remove" size={14} color={colors.textSecondary} />
                  </Pressable>
                  <View style={[styles.lvlPill, isOwned && styles.lvlPillOwned]}>
                    <Text style={[styles.lvlPillText, isOwned && styles.lvlPillTextOwned]}>
                      {isOwned ? `${t.header.level} ${currentLvl}` : '—'}
                    </Text>
                  </View>
                  <Pressable
                    onPress={() => {
                      Haptics.selectionAsync().catch(() => {});
                      setSkillLevel(
                        skill.id,
                        currentLvl === 0 ? skill.unlockTier : Math.min(20, currentLvl + 1),
                      );
                    }}
                    hitSlop={8}
                    accessibilityRole="button"
                    style={styles.miniStepBtn}
                  >
                    <Ionicons name="add" size={14} color={colors.textSecondary} />
                  </Pressable>
                </View>
              </View>

              <Text style={styles.skillDesc}>{resolveText(skill.description, state.language)}</Text>
              <Text style={styles.reqText}>{resolveText(skill.reqNote, state.language)}</Text>

              {skill.recommendedSupportIds.length > 0 ? (
                <View style={styles.supportsWrap}>
                  {skill.recommendedSupportIds.map((supId) => {
                    const sup = supportMap.get(supId);
                    if (!sup) return null;
                    const checked = Boolean(state.ownedSupports[sup.id]);
                    return (
                      <Pressable
                        key={sup.id}
                        onPress={() => {
                          Haptics.selectionAsync().catch(() => {});
                          toggleSupport(sup.id);
                        }}
                        style={[styles.supportChip, checked && styles.supportChipChecked]}
                      >
                        <Ionicons
                          name={checked ? 'checkmark-circle' : 'ellipse-outline'}
                          size={14}
                          color={checked ? colors.plant : colors.textMuted}
                        />
                        <DualLabel
                          term={sup.name}
                          style={[styles.supportChipText, checked && styles.supportChipTextChecked]}
                          subtitleStyle={styles.supportChipSub}
                        />
                        <Text style={styles.tierTag}>T{sup.tier}</Text>
                      </Pressable>
                    );
                  })}
                </View>
              ) : null}
            </View>
          );
        })}

        {/* External Guides */}
        <SectionHeader title={t.build.guidesTitle} />
        <View style={styles.card}>
          {build.externalGuides.map((guide, index) => (
            <Pressable
              key={guide.id}
              onPress={() => Linking.openURL(guide.url).catch(() => {})}
              style={[
                styles.guideRow,
                index < build.externalGuides.length - 1 && styles.guideRowBorder,
              ]}
            >
              <View style={{ flex: 1 }}>
                <Text style={styles.guideSource}>{guide.source}</Text>
                <Text style={styles.guideTitle}>{resolveText(guide.title, state.language)}</Text>
              </View>
              <Ionicons name="open-outline" size={18} color={colors.gold} />
            </Pressable>
          ))}
        </View>

        {/* Reset Progress */}
        <Pressable onPress={handleReset} style={styles.resetBtn}>
          <Ionicons name="refresh" size={15} color={colors.textMuted} />
          <Text style={styles.resetText}>{t.build.resetProgress}</Text>
        </Pressable>
      </ScrollView>
    </SafeAreaView>
  );
}

const styles = StyleSheet.create({
  safe: { flex: 1, backgroundColor: colors.bg },
  scroll: { flex: 1 },
  content: { padding: spacing.lg, paddingBottom: spacing.xxl + 12 },

  heroCard: {
    backgroundColor: colors.surface,
    borderRadius: radius.lg,
    borderWidth: 1,
    borderColor: colors.borderStrong,
    padding: spacing.lg,
  },
  heroTopRow: {
    flexDirection: 'row',
    alignItems: 'flex-start',
    justifyContent: 'space-between',
    gap: spacing.sm,
  },
  archetype: {
    ...typography.caption,
    color: colors.plant,
    marginTop: 4,
  },
  summary: {
    ...typography.body,
    color: colors.textSecondary,
    marginTop: spacing.md,
  },
  trackerRow: {
    flexDirection: 'row',
    gap: spacing.md,
    marginTop: spacing.lg,
    paddingTop: spacing.md,
    borderTopWidth: 1,
    borderTopColor: colors.border,
  },
  stepperBox: {
    flex: 1,
  },
  actBox: {
    flex: 1.5,
  },
  trackerLabel: {
    ...typography.micro,
    color: colors.textMuted,
    textTransform: 'uppercase',
    marginBottom: 6,
  },
  stepperControls: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    backgroundColor: colors.surfaceElevated,
    borderRadius: radius.md,
    borderWidth: 1,
    borderColor: colors.border,
    padding: 4,
  },
  stepBtn: {
    width: 30,
    height: 30,
    borderRadius: radius.sm,
    alignItems: 'center',
    justifyContent: 'center',
    backgroundColor: colors.surface,
  },
  levelValue: {
    fontSize: 16,
    fontWeight: '700',
    color: colors.gold,
    fontVariant: ['tabular-nums'],
  },
  actPills: {
    flexDirection: 'row',
    gap: 5,
  },
  actPill: {
    flex: 1,
    height: 38,
    borderRadius: radius.sm,
    alignItems: 'center',
    justifyContent: 'center',
    backgroundColor: colors.surfaceElevated,
    borderWidth: 1,
    borderColor: colors.border,
  },
  actPillActive: {
    backgroundColor: colors.goldBg,
    borderColor: colors.goldBorder,
  },
  actPillText: {
    fontSize: 12,
    fontWeight: '700',
    color: colors.textMuted,
  },
  actPillTextActive: {
    color: colors.gold,
  },

  segmentRow: {
    flexDirection: 'row',
    gap: spacing.sm,
    marginBottom: spacing.md,
  },
  segmentBtn: {
    flex: 1,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 6,
    paddingHorizontal: 8,
    paddingVertical: 9,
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
    fontSize: 12,
    fontWeight: '600',
    color: colors.textMuted,
    flexShrink: 1,
    textAlign: 'center',
  },
  segmentTextActive: {
    color: colors.gold,
  },

  card: {
    backgroundColor: colors.surface,
    borderRadius: radius.lg,
    borderWidth: 1,
    borderColor: colors.border,
    padding: spacing.lg,
  },
  cardSub: {
    ...typography.caption,
    color: colors.textMuted,
    marginBottom: spacing.md,
  },
  rotStep: {
    flexDirection: 'row',
    alignItems: 'flex-start',
    gap: spacing.md,
    marginBottom: spacing.md,
  },
  stepNumCircle: {
    width: 24,
    height: 24,
    borderRadius: radius.pill,
    backgroundColor: colors.goldBg,
    borderWidth: 1,
    borderColor: colors.goldBorder,
    alignItems: 'center',
    justifyContent: 'center',
    marginTop: 2,
  },
  stepNumText: {
    fontSize: 12,
    fontWeight: '700',
    color: colors.gold,
  },
  rotAction: {
    ...typography.body,
    color: colors.textSecondary,
    marginTop: 2,
  },

  skillCard: {
    backgroundColor: colors.surface,
    borderRadius: radius.lg,
    borderWidth: 1,
    borderColor: colors.border,
    padding: spacing.lg,
    marginBottom: spacing.md,
  },
  skillHeader: {
    flexDirection: 'row',
    alignItems: 'flex-start',
    justifyContent: 'space-between',
  },
  metaBadges: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 6,
    marginTop: 6,
  },
  skillLvlControl: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 4,
  },
  miniStepBtn: {
    width: 28,
    height: 28,
    borderRadius: radius.sm,
    backgroundColor: colors.surfaceElevated,
    borderWidth: 1,
    borderColor: colors.border,
    alignItems: 'center',
    justifyContent: 'center',
  },
  lvlPill: {
    minWidth: 46,
    paddingHorizontal: 6,
    height: 28,
    borderRadius: radius.sm,
    backgroundColor: colors.surfaceElevated,
    alignItems: 'center',
    justifyContent: 'center',
  },
  lvlPillOwned: {
    backgroundColor: colors.plantBg,
    borderWidth: 1,
    borderColor: colors.plantBorder,
  },
  lvlPillText: {
    fontSize: 12,
    fontWeight: '700',
    color: colors.textMuted,
    fontVariant: ['tabular-nums'],
  },
  lvlPillTextOwned: {
    color: colors.plant,
  },
  skillDesc: {
    ...typography.body,
    color: colors.textSecondary,
    marginTop: spacing.md,
  },
  reqText: {
    ...typography.caption,
    color: colors.textMuted,
    marginTop: 6,
  },
  supportsWrap: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 8,
    marginTop: spacing.md,
    paddingTop: spacing.md,
    borderTopWidth: 1,
    borderTopColor: colors.border,
  },
  supportChip: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 6,
    backgroundColor: colors.surfaceElevated,
    borderRadius: radius.md,
    borderWidth: 1,
    borderColor: colors.border,
    paddingHorizontal: 10,
    paddingVertical: 6,
  },
  supportChipChecked: {
    backgroundColor: colors.plantBg,
    borderColor: colors.plantBorder,
  },
  supportChipText: {
    fontSize: 12,
    fontWeight: '600',
    color: colors.textPrimary,
  },
  supportChipTextChecked: {
    color: colors.plant,
  },
  supportChipSub: {
    fontSize: 10,
  },
  tierTag: {
    fontSize: 10,
    fontWeight: '700',
    color: colors.gold,
    marginLeft: 2,
  },

  guideRow: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    paddingVertical: spacing.md,
    gap: spacing.md,
  },
  guideRowBorder: {
    borderBottomWidth: 1,
    borderBottomColor: colors.border,
  },
  guideSource: {
    ...typography.micro,
    color: colors.gold,
    textTransform: 'uppercase',
  },
  guideTitle: {
    ...typography.h3,
    color: colors.textPrimary,
    marginTop: 2,
  },

  resetBtn: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 6,
    marginTop: spacing.xl,
    paddingVertical: 10,
  },
  resetText: {
    ...typography.caption,
    color: colors.textMuted,
  },
});
