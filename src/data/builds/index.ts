import { BuildDefinition } from '@/types/build';
import { plantOracleDruidBuild } from './plantOracleDruid';

/**
 * Registry of all builds shipped in ExileTome.
 * Adding future PoE 2 builds only requires appending a BuildDefinition here.
 */
export const BUILDS: BuildDefinition[] = [plantOracleDruidBuild];

export function getBuildById(id: string): BuildDefinition {
  return BUILDS.find((b) => b.id === id) ?? BUILDS[0];
}
