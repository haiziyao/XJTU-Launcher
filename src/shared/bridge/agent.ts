import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type {
  AgentConversation,
  AgentEvent,
  AgentMemory,
  AgentPresetInput,
  AgentPresetKind,
  AgentPresets,
  AgentSummary,
  AgentToolInfo,
  AgentWorkspace,
  ExposeStatus,
  ExposeTool,
  McpServer,
  McpTool,
  McpTransport,
  ModelListInput,
  ModelProviders,
  ProviderBalance,
  ProviderInput,
} from '../../types';
import { requireNative } from './core';

export const agentBridge = {
  async modelProviders(): Promise<ModelProviders> {
    requireNative();
    return invoke('list_model_providers');
  },
  async saveProvider(input: ProviderInput): Promise<void> {
    requireNative();
    return invoke('save_model_provider', { input });
  },
  async removeProvider(id: string): Promise<void> {
    requireNative();
    return invoke('remove_model_provider', { id });
  },
  async selectProvider(id: string): Promise<void> {
    requireNative();
    return invoke('select_model_provider', { id });
  },
  async saveProviderModels(id: string, models: string[]): Promise<void> {
    requireNative();
    return invoke('save_provider_models', { id, models });
  },
  async setProviderModel(id: string, model: string): Promise<void> {
    requireNative();
    return invoke('set_provider_model', { id, model });
  },
  async revealProviderKey(id: string): Promise<string> {
    requireNative();
    return invoke('reveal_provider_key', { id });
  },
  async testProvider(id: string): Promise<number> {
    requireNative();
    return invoke('test_provider', { id });
  },
  async providerBalance(id: string): Promise<ProviderBalance | null> {
    requireNative();
    return invoke('provider_balance', { id });
  },
  async listProviderModels(input: ModelListInput): Promise<string[]> {
    requireNative();
    return invoke('list_provider_models', { input });
  },
  async mcpServers(): Promise<McpServer[]> {
    requireNative();
    return invoke('list_mcp_servers');
  },
  async saveMcpServer(input: {
    id: string | null;
    name: string;
    transport: McpTransport;
  }): Promise<string> {
    requireNative();
    return invoke('save_mcp_server', { input });
  },
  async removeMcpServer(id: string): Promise<void> {
    requireNative();
    return invoke('remove_mcp_server', { id });
  },
  async setMcpEnabled(id: string, enabled: boolean): Promise<void> {
    requireNative();
    return invoke('set_mcp_server_enabled', { id, enabled });
  },
  async probeMcpServer(id: string): Promise<McpTool[]> {
    requireNative();
    return invoke('probe_mcp_server', { id });
  },
  async agentList(): Promise<AgentSummary[]> {
    requireNative();
    return invoke('agent_list');
  },
  async agentGet(id: string): Promise<AgentConversation> {
    requireNative();
    return invoke('agent_get', { id });
  },
  async agentNew(workspaceId: string | null = null): Promise<AgentConversation> {
    requireNative();
    return invoke('agent_new', { workspaceId });
  },
  async agentLastOpened(): Promise<string | null> {
    requireNative();
    return invoke('agent_last_opened');
  },
  async agentSetLastOpened(id: string | null): Promise<void> {
    requireNative();
    return invoke('agent_set_last_opened', { id });
  },
  async agentWorkspaces(): Promise<AgentWorkspace[]> {
    requireNative();
    return invoke('agent_workspaces');
  },
  async agentSetWorkspace(id: string, workspaceId: string | null): Promise<void> {
    requireNative();
    return invoke('agent_set_workspace', { id, workspaceId });
  },
  async agentCreateWorkspace(name: string): Promise<AgentWorkspace> {
    requireNative();
    return invoke('agent_create_workspace', { name });
  },
  async agentDelete(id: string): Promise<void> {
    requireNative();
    return invoke('agent_delete', { id });
  },
  async agentRename(id: string, title: string): Promise<void> {
    requireNative();
    return invoke('agent_rename', { id, title });
  },
  async agentSend(input: {
    conversationId: string;
    requestId: string;
    content: string;
    providerId: string | null;
    model: string | null;
    skillIds: string[];
  }): Promise<void> {
    requireNative();
    return invoke('agent_send', { input });
  },
  async agentPresets(): Promise<AgentPresets> {
    requireNative();
    return invoke('agent_presets');
  },
  async agentSavePreset(input: AgentPresetInput): Promise<string> {
    requireNative();
    return invoke('agent_save_preset', { input });
  },
  async agentRemovePreset(kind: AgentPresetKind, id: string): Promise<void> {
    requireNative();
    return invoke('agent_remove_preset', { kind, id });
  },
  async agentMemories(): Promise<AgentMemory[]> {
    requireNative();
    return invoke('agent_memories');
  },
  async agentSaveMemory(id: string | null, content: string): Promise<AgentMemory> {
    requireNative();
    return invoke('agent_save_memory', { id, content });
  },
  async agentRemoveMemory(id: string): Promise<void> {
    requireNative();
    return invoke('agent_remove_memory', { id });
  },
  async agentSetRole(id: string, roleId: string | null): Promise<void> {
    requireNative();
    return invoke('agent_set_role', { id, roleId });
  },
  async agentPin(id: string, pinned: boolean): Promise<void> {
    requireNative();
    return invoke('agent_pin', { id, pinned });
  },
  async agentCancel(requestId: string): Promise<void> {
    requireNative();
    return invoke('agent_cancel', { requestId });
  },
  async agentTools(): Promise<AgentToolInfo[]> {
    requireNative();
    return invoke('agent_tools');
  },
  async exposeStatus(): Promise<ExposeStatus> {
    requireNative();
    return invoke('expose_status');
  },
  async exposeTools(): Promise<ExposeTool[]> {
    requireNative();
    return invoke('expose_tools');
  },
  async setExposeEnabled(enabled: boolean): Promise<ExposeStatus> {
    requireNative();
    return invoke('expose_set_enabled', { enabled });
  },
  async setExposePort(port: number): Promise<ExposeStatus> {
    requireNative();
    return invoke('expose_set_port', { port });
  },
  async probeExpose(): Promise<void> {
    requireNative();
    return invoke('expose_probe');
  },
  async onAgent(callback: (event: AgentEvent) => void): Promise<() => void> {
    requireNative();
    return listen<AgentEvent>('agent-event', (e) => callback(e.payload));
  },
};
