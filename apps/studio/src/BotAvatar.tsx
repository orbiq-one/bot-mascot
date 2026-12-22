import { fluffy } from 'open-bot-avatar/materials/fluffy';
import { glass } from 'open-bot-avatar/materials/glass';
import { matte } from 'open-bot-avatar/materials/matte';
import { metal } from 'open-bot-avatar/materials/metal';
import { soft } from 'open-bot-avatar/materials/soft';
import type { MaterialName } from './studio/look';

import { useEffect, useRef, type CSSProperties } from 'react';
import { mountAvatar, type AvatarOptions, type MountedAvatar } from 'open-bot-avatar/dom';

const materials = { flat: 'flat', fluffy, glass, matte, metal, soft } as const;

export interface BotAvatarProps extends Omit<AvatarOptions, 'material'> {
  material?: MaterialName;
  /** Width and height (the avatar is square): a number of pixels or any CSS length. Omit to fill the width. */
  size?: number | string;
  className?: string;
  style?: CSSProperties;
}

/**
 * The site's React wrapper around mountAvatar: a live avatar (painted to a canvas; it idles, blinks,
 * changes state and mood smoothly and, with `followPointer`, looks toward the cursor), or with `still` a
 * single static image. The Docs page shows the same pattern for other apps to copy.
 */
export function BotAvatar({ size, className, style, ...options }: BotAvatarProps) {
  const host = useRef<HTMLDivElement>(null);
  const avatar = useRef<MountedAvatar | null>(null);
  const latest = useRef(options);
  latest.current = options;

  useEffect(() => {
    if (!host.current) return;
    const mounted = mountAvatar(host.current, { ...latest.current, material: materials[latest.current.material ?? 'flat'] });
    avatar.current = mounted;
    return () => {
      mounted.destroy();
      avatar.current = null;
    };
  }, []);

  const { definition, material, color, eyeColor, depth, state, mood, followPointer, lookAt, holdGaze, view, reducedMotion, still, detail, label } = options;
  useEffect(() => {
    avatar.current?.update({ ...latest.current, material: materials[latest.current.material ?? 'flat'] });
  }, [definition, material, color, eyeColor, depth, state, mood, followPointer, lookAt, holdGaze, view, reducedMotion, still, detail, label]);

  return (
    <div
      ref={host}
      className={className}
      // mountAvatar makes a static box relative; a class or style may position it otherwise.
      style={{ aspectRatio: '1 / 1', width: size, ...style }}
    />
  );
}
