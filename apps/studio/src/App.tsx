import { BotAvatar } from './BotAvatar';
import { LOGO, LOGO_COLOR } from './logo';
import { Studio } from './Studio';
import { useStoredState } from './studio/hooks';
import { DEFAULT_LOOK, reviveLook } from './studio/look';

export function App() {
  const [look, setLook] = useStoredState('open-bot-avatar:look', DEFAULT_LOOK, reviveLook);
  return (
    <div className="avatar-studio route-studio">
      <header className="site-top">
        <a className="brand" href="#/" aria-label="Bot Mascot Studio, home">
          <BotAvatar className="avatar-view brand-avatar" definition={LOGO} color={LOGO_COLOR} followPointer label="" />
          <span className="brand-name">Bot Mascot Studio</span>
        </a>
        <nav className="site-nav" aria-label="Site">
          <span style={{ fontSize: '0.8rem', opacity: 0.7 }}>Rust + WASM + wgpu</span>
        </nav>
      </header>
      <Studio look={look} setLook={setLook} />
    </div>
  );
}
