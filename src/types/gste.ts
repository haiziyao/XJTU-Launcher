//! GSTE (研究生评教) domain types.

/** The sixteen list fields carried unchanged to the questionnaire and submit. */
export interface GsteParams {
  assessment: string;
  bjid: string;
  bjmc: string;
  data_jxb_id: string;
  data_jxb_js_id: string;
  jsbh: string;
  jsxm: string;
  jxb_sj_ok: string;
  kcbh: string;
  kcmc: string;
  kcywmc: string;
  kkdw: string;
  lang: string;
  skls_duty: string;
  termcode: string;
  termname: string;
}

export interface GsteAssessment extends GsteParams {
  finished: boolean;
}

export interface GsteOption {
  value: string;
  label: string;
  selected: boolean;
}

export interface GsteQuestion {
  id: string;
  name: string;
  /** Question text; the school's form calls it `view`. */
  view: string;
  kind: 'radio' | 'checkbox' | 'select' | 'text' | 'textarea';
  required: boolean;
  value: string;
  options: GsteOption[];
}

export interface GstePreview {
  id: string;
  accountId: string;
  expiresInSeconds: number;
  course: string;
  teacher: string;
  term: string;
  assessment: string;
  questions: GsteQuestion[];
}

export interface GsteAnswer {
  name: string;
  value: string;
}

export interface GsteSubmission {
  id: string;
  answers: GsteAnswer[];
}

export interface GsteOutcome {
  status: 'preview' | 'submitted' | 'failed' | 'unknown';
  message: string;
  course: string;
  teacher: string;
}
