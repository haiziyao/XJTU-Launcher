export interface HttpPanelToken {
  id: string;
  label: string;
  masked: string | null;
}

export interface HttpPanelStatus {
  credential: string | null;
  accessToken: string | null;
  tokens: HttpPanelToken[];
}

export interface HttpPanelRequestInput {
  method: string;
  url: string;
  body?: string;
  headers?: [string, string][];
  captureToken?: boolean;
  followRedirects?: boolean;
}

export interface HttpPanelRefreshedProfile {
  masked: string;
  /** Unix seconds from the JWT exp claim. */
  expiresAt: number;
}

export interface HttpPanelResponse {
  status: number;
  headers: [string, string][];
  body: string;
  contentType: string;
  durationMs: number;
  credential: string | null;
  accessToken: string | null;
  /** True when the backend logged in automatically to obtain accessToken. */
  autoLogin: boolean;
}

export interface PanelHeader {
  key: string;
  value: string;
}

export interface PanelRequest {
  id: string;
  name: string;
  method: string;
  url: string;
  headers: PanelHeader[];
  body: string;
  captureToken: boolean;
  /** Defaults to true. 302/301 APIs set false so the Location stays visible. */
  followRedirects?: boolean;
}

export interface PanelFolder {
  id: string;
  name: string;
  requests: PanelRequest[];
  folders: PanelFolder[];
}

export interface PanelCollection {
  id: string;
  name: string;
  requests: PanelRequest[];
  folders: PanelFolder[];
  /** Local OpenAPI / Postman JSON file this collection was parsed from. */
  source?: string;
}

export interface PanelSettings {
  collections: PanelCollection[];
  /** The built-in LMS request collection was already offered once. */
  lmsSeeded?: boolean;
}
