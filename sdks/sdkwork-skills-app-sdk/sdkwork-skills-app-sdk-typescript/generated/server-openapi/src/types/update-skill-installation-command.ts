import type { SkillInstallationTargetCommand } from './skill-installation-target-command';

export interface UpdateSkillInstallationCommand {
  expectedVersion: string;
  installStatus: 'installed' | 'disabled' | 'removed';
  artifactId?: string;
  config?: Record<string, unknown>;
  target?: SkillInstallationTargetCommand;
}
