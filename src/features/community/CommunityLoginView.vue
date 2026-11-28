<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { ShieldCheck } from 'lucide-vue-next';
import PageHeader from '../../components/ui/PageHeader.vue';
import UiButton from '../../components/ui/UiButton.vue';
import { COMMUNITY_SECTIONS } from './community';

/**
 * Community center gate. ApiHub has no separate community password: the page
 * signs in with the bound campus identity (student number + 学籍 token), which
 * the backend keeps off the page. The left half previews what is inside.
 */
const props = defineProps<{
  studentNo: string | null;
  nickname: string | null;
  hasAccount: boolean;
  needsRegister: boolean;
  /** ApiHub pre-created this account; its first login needs the terms accepted. */
  seeded: boolean;
  /** The last login answered HTTP 428; ask for the terms before retrying. */
  needsPrivacyConsent: boolean;
  busy: boolean;
  error: string;
}>();

const emit = defineEmits<{
  login: [payload: { privacyAccepted: boolean }];
  register: [payload: { nickname: string | null; privacyAccepted: boolean }];
  settings: [];
}>();

// The prop `nickname` is the existing community nickname shown to registered
// users; this ref holds the new nickname typed on the registration form.
const nicknameInput = ref('');
const privacyAccepted = ref(false);

// A fresh registration form starts unchecked; re-opening the gate must not
// carry a previous consent forward.
watch(
  () => props.needsRegister,
  (needs) => {
    if (needs) {
      nicknameInput.value = '';
      privacyAccepted.value = false;
    }
  },
);

// A 428 response opens the consent block; it must start unchecked even when a
// previous registration form had already been ticked.
watch(
  () => props.needsPrivacyConsent,
  (needs) => {
    if (needs) privacyAccepted.value = false;
  },
);

const previewSections = COMMUNITY_SECTIONS;
const canSubmit = computed(
  () =>
    props.hasAccount &&
    !props.busy &&
    (!props.needsRegister || privacyAccepted.value) &&
    (!props.needsPrivacyConsent || privacyAccepted.value),
);

function submit() {
  if (!canSubmit.value) return;
  if (props.needsRegister) {
    emit('register', {
      nickname: nicknameInput.value.trim() || null,
      privacyAccepted: true,
    });
  } else if (props.needsPrivacyConsent) {
    emit('login', { privacyAccepted: true });
  } else {
    emit('login', { privacyAccepted: false });
  }
}

function sectionStyle(section: (typeof COMMUNITY_SECTIONS)[number]) {
  return {
    '--section-accent': section.accent,
    '--section-soft': section.accentSoft,
  };
}
</script>

<template>
  <section class="desktop-page community-login">
    <PageHeader title="社区广场" description="登录后进入社区中心" />

    <div class="community-login-split">
      <div class="community-login-preview">
        <span class="login-eyebrow">社区中心</span>
        <h2 class="login-headline">登录后，看看校园里都在聊什么</h2>
        <p class="login-lead">
          社团、课程攻略、校园生活、生涯分享、资源站点和帖子中心，都收在同一个地方。
        </p>
        <ul class="login-section-list">
          <li
            v-for="section in previewSections"
            :key="section.id"
            class="login-section"
            :style="sectionStyle(section)"
          >
            <span class="login-section-icon" aria-hidden="true">
              <component :is="section.icon" :size="16" :stroke-width="1.9" />
            </span>
            <span class="login-section-copy">
              <strong>{{ section.title }}</strong>
              <small>{{ section.description }}</small>
            </span>
          </li>
        </ul>
        <p class="login-note">登录后可以收藏板块、搜索内容、打开资源站点；收藏只保存在本机。</p>
      </div>

      <div class="community-login-panel">
        <form class="login-card" @submit.prevent="submit">
          <span class="login-badge" aria-hidden="true">
            <ShieldCheck :size="18" :stroke-width="1.8" />
          </span>
          <h2>社区中心</h2>

          <template v-if="!hasAccount">
            <p class="login-copy">社区账号使用校园身份，需要先在账号设置里添加校园账号。</p>
            <UiButton
              variant="primary"
              type="button"
              class="login-submit"
              @click="emit('settings')"
            >
              去账号设置
            </UiButton>
          </template>

          <template v-else>
            <p class="login-copy">使用校园身份进入社区，不需要单独的社区密码。</p>
            <p v-if="seeded && !needsPrivacyConsent" class="login-seeded">
              这是为你预建的账号，首次登录需同意条款。
            </p>

            <template v-if="needsRegister">
              <span class="login-status is-new">未注册账号</span>
              <div class="login-identity">
                <span>学号</span>
                <strong>{{ studentNo || '—' }}</strong>
              </div>
              <label class="login-field">
                <span>昵称（可选）</span>
                <input
                  v-model.trim="nicknameInput"
                  type="text"
                  maxlength="24"
                  autocomplete="nickname"
                  placeholder="留空则使用真实姓名"
                />
              </label>
              <label class="login-consent">
                <input v-model="privacyAccepted" type="checkbox" />
                <span>我已阅读并同意，用学号与姓名创建社区账号</span>
              </label>
              <UiButton variant="primary" type="submit" class="login-submit" :disabled="!canSubmit">
                {{ busy ? '正在注册…' : '注册并登录' }}
              </UiButton>
            </template>

            <template v-else-if="needsPrivacyConsent">
              <span class="login-status is-new">需要同意条款</span>
              <div class="login-identity">
                <span>学号</span>
                <strong>{{ studentNo || '—' }}</strong>
              </div>
              <label class="login-consent">
                <input v-model="privacyAccepted" type="checkbox" />
                <span>我已阅读并同意，用学号与姓名登录社区账号</span>
              </label>
              <UiButton variant="primary" type="submit" class="login-submit" :disabled="!canSubmit">
                {{ busy ? '正在登录…' : '同意并登录' }}
              </UiButton>
            </template>

            <template v-else-if="nickname">
              <span class="login-status is-known">已有绑定账号</span>
              <div class="login-identity">
                <span>昵称</span>
                <strong>{{ nickname }}</strong>
              </div>
              <div class="login-identity">
                <span>学号</span>
                <strong>{{ studentNo || '—' }}</strong>
              </div>
              <UiButton variant="primary" type="submit" class="login-submit" :disabled="!canSubmit">
                {{ busy ? '正在登录…' : '登录' }}
              </UiButton>
            </template>

            <template v-else>
              <span class="login-status">校园账号</span>
              <div class="login-identity">
                <span>学号</span>
                <strong>{{ studentNo || '—' }}</strong>
              </div>
              <UiButton variant="primary" type="submit" class="login-submit" :disabled="!canSubmit">
                {{ busy ? '正在登录…' : '使用校园账号登录' }}
              </UiButton>
            </template>
          </template>

          <p v-if="error" class="login-error" role="alert">{{ error }}</p>
          <p class="login-foot">社区登录凭证只保存在本机，不会发给其他插件。</p>
        </form>
      </div>
    </div>
  </section>
</template>

<style scoped>
.community-login {
  padding-bottom: 8px;
}

.community-login-split {
  display: grid;
  grid-template-columns: minmax(0, 1.1fr) minmax(320px, 0.9fr);
  gap: 22px;
  align-items: stretch;
}

.community-login-preview,
.login-card {
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--panel, var(--surface));
  box-shadow: var(--shadow-xs);
}

.community-login-preview {
  display: flex;
  flex-direction: column;
  padding: 26px 26px 22px;
}

.login-eyebrow {
  color: var(--accent);
  font-size: 11.5px;
  font-weight: 650;
  letter-spacing: 0.08em;
}

.login-headline {
  margin: 10px 0 8px;
  color: var(--text);
  font-size: 23px;
  font-weight: 650;
  line-height: 1.35;
}

.login-lead {
  margin: 0;
  color: var(--text-secondary);
  font-size: 13px;
  line-height: 1.65;
}

.login-section-list {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
  margin: 20px 0 0;
  padding: 0;
  list-style: none;
}

.login-section {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 10px 12px;
  border-radius: var(--radius);
  background: var(--control-bg-subtle);
}

.login-section-icon {
  display: grid;
  flex: 0 0 auto;
  place-items: center;
  width: 30px;
  height: 30px;
  border-radius: 9px;
  background: var(--section-soft);
  color: var(--section-accent);
}

.login-section-copy {
  display: grid;
  gap: 2px;
  min-width: 0;
}

.login-section-copy strong {
  color: var(--text);
  font-size: 12.5px;
  font-weight: 600;
}

.login-section-copy small {
  color: var(--text-tertiary);
  font-size: 11.5px;
  line-height: 1.45;
}

.login-note {
  margin: auto 0 0;
  padding-top: 18px;
  color: var(--text-tertiary);
  font-size: 11.5px;
  line-height: 1.6;
}

.community-login-panel {
  display: grid;
  place-items: center;
}

.login-card {
  display: block;
  width: 100%;
  max-width: 380px;
  padding: 24px;
  box-shadow: var(--shadow-md);
}

.login-badge {
  display: grid;
  place-items: center;
  width: 34px;
  height: 34px;
  margin-bottom: 12px;
  border-radius: 10px;
  background: var(--accent-soft, var(--control-bg-subtle));
  color: var(--accent);
}

.login-card h2 {
  margin: 0;
  color: var(--text);
  font-size: 17px;
  font-weight: 650;
}

.login-copy {
  margin: 6px 0 0;
  color: var(--text-secondary);
  font-size: 12.5px;
  line-height: 1.6;
}

.login-seeded {
  margin: 10px 0 0;
  padding: 8px 10px;
  border-radius: var(--radius);
  background: var(--accent-soft, var(--control-bg-subtle));
  color: var(--accent);
  font-size: 12px;
  line-height: 1.5;
}

.login-status {
  display: inline-flex;
  align-self: flex-start;
  margin-top: 14px;
  padding: 3px 8px;
  border-radius: var(--radius-full);
  background: var(--control-bg-subtle);
  color: var(--text-secondary);
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.02em;
}

.login-status.is-known {
  background: var(--accent-soft);
  color: var(--accent);
}

.login-identity {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin: 10px 0 0;
  padding: 9px 12px;
  border-radius: var(--radius);
  background: var(--control-bg-subtle);
  color: var(--text-tertiary);
  font-size: 12px;
}

.login-identity strong {
  color: var(--text);
  font-size: 12.5px;
  font-weight: 600;
  letter-spacing: 0.04em;
}

.login-field {
  display: grid;
  gap: 6px;
  margin-top: 14px;
  color: var(--text-secondary);
  font-size: 12px;
}

.login-field input {
  height: 36px;
  padding: 0 10px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--control-bg);
  color: var(--text);
  font: inherit;
  font-size: 13px;
  outline: none;
}

.login-field input:focus-visible {
  border-color: var(--accent);
  box-shadow: var(--focus-ring);
}

.login-consent {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  margin: 12px 0 2px;
  color: var(--text-secondary);
  font-size: 12px;
  line-height: 1.5;
}

.login-consent input {
  flex: 0 0 auto;
  margin-top: 2px;
  accent-color: var(--accent);
}

.login-submit {
  width: 100%;
  margin-top: 16px;
}

.login-error {
  margin: 12px 0 0;
  color: var(--danger);
  font-size: 12px;
  line-height: 1.55;
  overflow-wrap: anywhere;
}

.login-foot {
  margin: 14px 0 0;
  color: var(--text-tertiary);
  font-size: 11.5px;
  line-height: 1.55;
}

@media (max-width: 860px) {
  .community-login-split {
    grid-template-columns: minmax(0, 1fr);
  }
  .community-login-panel {
    order: -1;
  }
}

@media (max-width: 640px) {
  .login-section-list {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
