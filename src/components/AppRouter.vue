<script setup lang="ts">
import { ArrowLeft, LoaderCircle } from 'lucide-vue-next';
import { FONT_PLUGIN_ID } from '../features/appearance/fonts';
import type { CaptureTarget } from '../features/ppt-capture/capture/target';
import type { SettingsSection } from '../composables/useAppShellState';
import type {
  AccountStatus,
  AppConfig,
  CampusNoticeBoard,
  Course,
  FontPluginSettings,
  Plugin,
  Timetable,
} from '../types';
import HomeView from '../features/home/HomeView.vue';
import AccountsView from '../features/accounts/AccountsView.vue';
import PersonalView from '../features/personal/PersonalView.vue';
import SettingsView from '../features/settings/SettingsView.vue';
import CommunityView from '../features/community/CommunityView.vue';
import WorkbenchView from '../features/workbench/WorkbenchView.vue';
import AgentView from '../features/agent/AgentView.vue';
import AgentSettingsView from '../features/agent/AgentSettingsView.vue';
import HomeThemeView from '../features/appearance/HomeThemeView.vue';
import PluginMarketView from '../features/plugins/PluginMarketView.vue';
import LinksView from '../features/home/LinksView.vue';
import TimetableView from '../features/campus/TimetableView.vue';
import CampusView from '../features/campus/CampusView.vue';
import PptCaptureView from '../features/ppt-capture/PptCaptureView.vue';
import HttpPanelView from '../features/http-panel/HttpPanelView.vue';
import DesktopPetView from '../features/appearance/DesktopPetView.vue';
import FontBeautifyView from '../features/appearance/FontBeautifyView.vue';
import LibraryView from '../features/library/LibraryView.vue';
import TeamWorkView from '../features/teamwork/TeamWorkView.vue';
import LmsDriveView from '../features/lms-drive/LmsDriveView.vue';
import AdminView from '../features/admin/AdminView.vue';
import EmptyState from './ui/EmptyState.vue';
import UiButton from './ui/UiButton.vue';

const LMS_DRIVE_PLUGIN_ID = 'cn.xjtu.lms-drive';

defineProps<{
  ready: boolean;
  route: string;
  settingsSection: SettingsSection;
  config: AppConfig;
  configLoaded: boolean;
  saving: boolean;
  sortedPlugins: Plugin[];
  activePlugin: Plugin | undefined;
  campusScope: string;
  account: AccountStatus;
  displayName: string;
  displayAvatar: string | null | undefined;
  now: Date;
  timetable: Timetable | null;
  timetableEnabled: boolean;
  todayCourses: Course[];
  notices: CampusNoticeBoard | null;
  noticesLoading: boolean;
  noticesError: string;
  scheduleLoading: boolean;
  scheduleError: string;
  fontSettings: FontPluginSettings;
  captureTarget: CaptureTarget | null;
}>();

const emit = defineEmits<{
  navigate: [route: string];
  persist: [config: AppConfig];
  openLink: [url: string];
  refreshTimetable: [];
  refreshNotices: [];
  togglePlugin: [id: string];
  togglePluginSidebar: [id: string];
  disablePlugin: [id: string];
  reloadAccount: [];
  refreshAccountStatus: [];
  updateTimetable: [timetable: Timetable];
  updateFontSettings: [settings: FontPluginSettings];
  capture: [target: CaptureTarget];
}>();
</script>

<template>
  <EmptyState v-if="!ready" :icon="LoaderCircle" busy title="正在载入…" />
  <HomeView
    v-else-if="route === 'home'"
    :config="config"
    :plugins="sortedPlugins"
    :account="account"
    :connected="account.connected"
    :display-name="account.connected ? displayName : ''"
    :avatar="displayAvatar"
    :now="now"
    :timetable="timetable"
    :has-timetable="!!timetable"
    :timetable-enabled="timetableEnabled"
    :courses="todayCourses"
    :notices="notices"
    :notices-loading="noticesLoading"
    :notices-error="noticesError"
    :loading="scheduleLoading"
    :error="scheduleError"
    :saving="saving || !configLoaded"
    @link="emit('openLink', $event)"
    @refresh="emit('refreshTimetable')"
    @refresh-notices="emit('refreshNotices')"
    @toggle="emit('togglePlugin', $event)"
    @account="emit('navigate', 'accounts')"
    @open="emit('navigate', $event)"
  />
  <PersonalView
    v-else-if="route === 'personal'"
    :config="config"
    :account="account"
    :saving="saving"
    @update="emit('persist', $event)"
    @accounts="emit('navigate', 'accounts')"
  />
  <SettingsView
    v-else-if="route === 'settings'"
    :initial-section="settingsSection"
    :config="config"
    :saving="saving"
    @update="emit('persist', $event)"
  />
  <CommunityView v-else-if="route === 'community'" @accounts="emit('navigate', 'accounts')" />
  <WorkbenchView v-else-if="route === 'workbench'" :key="campusScope" />
  <AgentView v-else-if="route === 'agent'" @settings="emit('navigate', 'cn.xjtu.agent-settings')" />
  <AgentSettingsView
    v-else-if="activePlugin?.page.type === 'agentSettings'"
    :key="activePlugin.id"
    :config="config"
    :saving="saving || !configLoaded"
    @agent="emit('navigate', 'agent')"
    @update="emit('persist', $event)"
  />
  <HomeThemeView
    v-else-if="activePlugin?.page.type === 'homeTheme'"
    :key="activePlugin.id"
    :config="config"
    :saving="saving || !configLoaded"
    @update="emit('persist', $event)"
  />
  <div v-else-if="route === 'accounts'" class="subpage">
    <UiButton variant="ghost" size="sm" class="back-button" @click="emit('navigate', 'personal')">
      <ArrowLeft :size="14" /><span>个人</span>
    </UiButton>
    <AccountsView @changed="emit('reloadAccount')" />
  </div>
  <PluginMarketView
    v-else-if="route === 'market'"
    :plugins="sortedPlugins"
    :config="config"
    :saving="saving || !configLoaded"
    @toggle="emit('togglePlugin', $event)"
    @open="emit('navigate', $event)"
  />
  <TimetableView
    v-else-if="activePlugin?.page.type === 'timetable'"
    :timetable="timetable"
    :connected="account.connected"
    :loading="scheduleLoading"
    :error="scheduleError"
    @refresh="emit('refreshTimetable')"
    @account="emit('navigate', 'accounts')"
    @updated="emit('updateTimetable', $event)"
  />
  <CampusView
    v-else-if="activePlugin?.page.type === 'campus'"
    :key="campusScope"
    :name="activePlugin.name"
    :avatar="displayAvatar"
    :preset="activePlugin.page.preset ?? 'all'"
    :degree="account.degree"
    :access-mode="account.accessMode ?? null"
    :direct-session="account.directSession ?? false"
    @direct-session="emit('refreshAccountStatus')"
    @capture="emit('capture', $event)"
  />
  <DesktopPetView v-else-if="activePlugin?.page.type === 'desktopPet'" />
  <FontBeautifyView
    v-else-if="activePlugin?.page.type === 'fontBeautify'"
    :settings="fontSettings"
    :sidebar-visible="!config.sidebarHiddenPlugins.includes(FONT_PLUGIN_ID)"
    :saving="saving || !configLoaded"
    @update="emit('updateFontSettings', $event)"
    @toggle-sidebar="emit('togglePluginSidebar', activePlugin.id)"
  />
  <LibraryView v-else-if="activePlugin?.page.type === 'library'" />
  <TeamWorkView v-else-if="activePlugin?.page.type === 'teamWork'" />
  <LmsDriveView
    v-else-if="activePlugin?.page.type === 'lmsDrive'"
    :sidebar-visible="!config.sidebarHiddenPlugins.includes(LMS_DRIVE_PLUGIN_ID)"
    :saving-plugin="saving || !configLoaded"
    @toggle-sidebar="emit('togglePluginSidebar', activePlugin.id)"
    @disable-plugin="emit('disablePlugin', activePlugin.id)"
  />
  <AdminView v-else-if="activePlugin?.page.type === 'admin'" :key="campusScope" />
  <HttpPanelView
    v-else-if="activePlugin?.page.type === 'httpPanel'"
    :key="activePlugin.id"
    :student-no="account.studentId ?? ''"
    :nickname="account.name ?? ''"
  />
  <PptCaptureView
    v-else-if="activePlugin?.page.type === 'pptCapture'"
    :key="activePlugin.id"
    :target="captureTarget"
    :scope="account.studentId ?? account.name ?? ''"
  />
  <LinksView
    v-else-if="activePlugin?.page.type === 'links'"
    :key="activePlugin.id"
    :name="activePlugin.name"
    :links="activePlugin.page.links"
    @open="emit('openLink', $event)"
  />
</template>
