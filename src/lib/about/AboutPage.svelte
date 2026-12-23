<!-- 關於（畫布 A39）：版本、開發初衷、連結、贊助與使用說明。 -->
<script lang="ts">
  import '#lib/case/case.css';
  import { BASE_LOCALE, getLocale, t, type MessageKey } from '#lib/i18n/index.svelte.ts';
  import { shortcutText } from '#lib/shortcuts.ts';
  import Button from '#lib/ui/Button.svelte';
  import { startTour } from '#lib/tour/tour.svelte.ts';
  // 版本號由 release-please 更新 package.json，這裡只讀取
  import { version } from '../../../package.json';
  import LinkProblem from './LinkProblem.svelte';
  import NoticesDialog from './NoticesDialog.svelte';
  import { openLink, type LinkName } from './links.ts';

  // 開發初衷是作者的原文，不改寫。平常只顯示第一句與摘要，按「閱讀全文」換成完整的內容
  const STORY = [
    'about.story.1',
    'about.story.2',
    'about.story.3',
    'about.story.4',
    'about.story.5',
    'about.story.6',
    'about.story.7',
    'about.story.8',
    'about.story.9'
  ] as const satisfies readonly MessageKey[];

  const links: { name: LinkName; label: MessageKey; shown: string }[] = [
    { name: 'website', label: 'about.links.website', shown: 'theranotes.net' },
    { name: 'source', label: 'about.links.source', shown: 'github.com/theranotes-dev/TheraNotes' },
    { name: 'feedback', label: 'about.links.feedback', shown: 'GitHub Discussions' }
  ];

  let fullStory = $state(false);
  let noticesOpen = $state(false);
  let failedLink = $state<LinkName | null>(null);

  async function open(name: LinkName) {
    failedLink = null;
    try {
      await openLink(name, t('about.contributors.window'));
    } catch (error) {
      console.error('開啟連結失敗:', error);
      failedLink = name;
    }
  }
</script>

<main class="cp-col screen">
  <nav class="cp-crumb" aria-label={t('settings.breadcrumb')}><b>{t('nav.about')}</b></nav>
  <LinkProblem bind:name={failedLink} />
  <div class="columns">
    <div class="cp-col primary">
      <section class="cp-pane cp-row identity">
        <img src="/logo.png" width="56" height="56" alt="" />
        <div class="cp-col names">
          <h1 class="cp-t2">TheraNotes</h1>
          <span class="cp-cap">{t('about.tagline')}</span>
          <span class="cp-mono">{t('about.version', { version })}</span>
        </div>
      </section>

      <section class="cp-pane cp-col story" aria-labelledby="about-story">
        <h2 id="about-story" class="cp-t3">{t('about.story.title')}</h2>
        <div id="about-story-text" class="cp-col text">
          {#if fullStory}
            {#each STORY as key (key)}<p>{t(key)}</p>{/each}
            <p class="signature">
              {t('about.story.name')}<br />
              <span class="cp-cap">{t('about.story.date')}</span>
              {#if getLocale() !== BASE_LOCALE}
                <br /><span class="cp-cap">{t('about.story.translated')}</span>
              {/if}
            </p>
          {:else}
            <p>{t('about.story.1')}</p>
            <p>{t('about.story.summary')}</p>
          {/if}
        </div>
        <button
          type="button"
          class="tn-btn tn-btn-ghost more"
          aria-expanded={fullStory}
          aria-controls="about-story-text"
          onclick={() => (fullStory = !fullStory)}
        >
          {t(fullStory ? 'about.story.less' : 'about.story.more')}
        </button>
      </section>

      <section class="cp-pane cp-col links" aria-labelledby="about-links">
        <h2 id="about-links" class="cp-t3">{t('about.links.title')}</h2>
        {#each links as link (link.name)}
          <button type="button" class="link-row" onclick={() => void open(link.name)}>
            <span>{t(link.label)}</span><span class="cp-mono">{link.shown}</span>
          </button>
        {/each}
        <button type="button" class="link-row" onclick={() => (noticesOpen = true)}>
          <span>{t('about.links.notices')}</span>
          <span class="cp-cap">{t('about.links.notices.view')}</span>
        </button>
      </section>
    </div>

    <aside class="cp-col secondary">
      <section class="cp-pane cp-col panel" aria-labelledby="about-support">
        <h2 id="about-support" class="cp-t3">{t('about.support.title')}</h2>
        <p class="cp-cap">{t('about.support.body')}</p>
        <div class="buttons">
          <Button variant="primary" onclick={() => void open('sponsor')}>
            {t('about.sponsor')}
          </Button>
          <Button onclick={() => void open('contributors')}>{t('about.contributors')}</Button>
        </div>
      </section>
      <section class="cp-pane cp-col panel" aria-labelledby="about-help">
        <h2 id="about-help" class="cp-t3">{t('about.help.title')}</h2>
        <div class="cp-row">
          <span class="cp-sp">{t('about.help.tour')}</span>
          <Button onclick={startTour}>{t('about.help.tour.start')}</Button>
        </div>
        <div class="cp-row">
          <span class="cp-sp">{t('about.help.shortcuts')}</span>
          <kbd class="tn-kbd">{shortcutText('help')}</kbd>
        </div>
      </section>
    </aside>
  </div>
</main>

<NoticesDialog bind:open={noticesOpen} />

<style>
  .screen {
    gap: 16px;
    padding: 16px 32px 32px;
  }
  .columns {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 24px;
  }
  .primary {
    flex: 1 1 480px;
    max-width: 640px;
    gap: 16px;
  }
  .secondary {
    flex: 0 1 340px;
    gap: 16px;
  }
  .identity {
    gap: 16px;
    padding: 20px 24px;
  }
  .names {
    gap: 2px;
  }
  .story,
  .panel {
    gap: 10px;
    padding: 20px 24px;
    font-size: 14px;
  }
  .text {
    gap: 10px;
  }
  .text p {
    margin: 0;
    font-size: 14px;
    line-height: 1.8;
  }
  .text .signature {
    text-align: right;
  }
  .more {
    align-self: flex-start;
    height: 24px;
    padding: 0;
    color: var(--brand-strong);
  }
  .links {
    gap: 4px;
    padding: 20px 24px;
  }
  .links h2 {
    margin-bottom: 6px;
  }
  .link-row {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 4px 16px;
    padding: 10px 0;
    border: 0;
    background: transparent;
    color: var(--ink);
    font: inherit;
    font-size: 15px;
    line-height: 1.5;
    text-align: left;
    cursor: pointer;
  }
  .link-row + .link-row {
    border-top: 1px solid var(--line);
  }
  .link-row:hover span:first-child {
    color: var(--brand-strong);
    text-decoration: underline;
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    margin-top: 4px;
  }
</style>
