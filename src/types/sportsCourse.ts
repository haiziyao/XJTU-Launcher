//! Sports-course score and homework payloads.
//!
//! The sports platform's `view/course/score.html` reads the score endpoint as
//! `data.total_score` plus a sibling `detail` list; the launcher adapter returns
//! only the `data` payload, so a published score arrives as an object with
//! `total_score` (the item `detail` list is not exposed yet), while an
//! unpublished term arrives as `[]`.
//!
//! Homework comes from `view/appadmin/course_manage/homework_list.html`, which
//! reads `data.homework_list` and `data.course_id`; each item uses the fields
//! below (`name`, `end_time`, `is_school`, `time_status`).

export interface SportsCourseScoreItem {
  name?: string;
  origin?: string | number;
  original_score?: string | number;
  weight?: string | number;
  score?: string | number;
  [key: string]: unknown;
}

/** One course-score row, or the single score object when the term has a score. */
export interface SportsCourseRow {
  course_id?: string | number;
  courseId?: string | number;
  courseid?: string | number;
  id?: string | number;
  name?: string;
  course_name?: string;
  courseName?: string;
  total_score?: string | number;
  score?: string | number;
  grade?: string;
  score_list?: SportsCourseScoreItem[];
  [key: string]: unknown;
}

export interface SportsCourseHomeworkItem {
  homework_id?: string | number;
  name?: string;
  end_time?: string;
  is_school?: string | number;
  time_status?: string | number;
  [key: string]: unknown;
}

export interface SportsCourseHomework {
  course_id?: string | number;
  homework_list?: SportsCourseHomeworkItem[];
  [key: string]: unknown;
}
