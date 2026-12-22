<!--
  語言切換（設計系統的 tn-lang；畫布 A0、A8、A20、A30）：側欄底部與登入前的畫面。
  選擇存在這台電腦，立即套用。設定頁「外觀與語言」用同一個設定，寫的是語言全名。
-->
<script lang="ts">
  import {
    getLocale,
    LOCALE_NAMES,
    LOCALES,
    setLocale,
    t,
    type MessageKey
  } from '#lib/i18n/index.svelte.ts';

  const uid = $props.id();
</script>

<div class="tn-lang" role="radiogroup" aria-label={t('language.label')}>
  {#each LOCALES as locale (locale)}
    <label lang={locale} title={LOCALE_NAMES[locale]}>
      <input
        type="radio"
        name="language-{uid}"
        value={locale}
        checked={getLocale() === locale}
        onchange={() => setLocale(locale)}
      />{t(`language.short.${locale}` as MessageKey)}
    </label>
  {/each}
</div>
