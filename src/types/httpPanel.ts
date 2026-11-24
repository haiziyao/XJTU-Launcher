export interface HttpPanelStatus {
  credential: string | null;
  accessToken: string | null;
}

export interface HttpPanelRequestInput {
  method: string;
  url: string;
  body?: string;
  inject?: 'none' | 'campus' | 'bearer';
  captureToken?: boolean;
}

export interface HttpPanelResponse {
  status: number;
  headers: [string, string][];
  body: string;
  contentType: string;
  durationMs: number;
  credential: string | null;
  accessToken: string | null;
}
