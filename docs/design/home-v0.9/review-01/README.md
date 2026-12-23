# 灵动白板 · 主页改版第一稿

2026-12-12 · 待评审 · 尚未获准实现

本轮只讨论主页和从主页展开的功能面板。各功能内部页面和返回方式暂缓。两张图均为设计参考，姓名、日程和日期使用示例数据。

## 主页

![白板默认状态](home.png)

- 左侧把「主页概览」换成「全部功能」，保留主要分区入口。底部的拼图和齿轮分别进入插件中心和应用设置。
- 头像下方摆放五个常用入口，图标配文字。头像进入个人资料，「个人画像」进入校园数据概览。
- 「最近待办」突出一项任务，「今日日程」承接当日安排。右上角的滑杆图标用于调整白板排布。

## 全部功能

![主页的全部功能浮层](all-functions.png)

面板在主页上展开，支持按名称搜索。关闭后回到原来的白板位置，保留正在看的日历月份。图中展示了 18 个示例入口，包括待办、成绩两个校园功能快捷方式。实际入口随插件启用状态和账号权限变化，插件中心继续负责管理插件。

## 出图记录

两张图均用内置 imagegen 生成，尺寸为 1536 × 1024。第一张使用[原主页参考图](../preview-light.png)，第二张使用本稿的 [home.png](home.png)。

<details>
<summary>主页出图提示词</summary>

```text
Use case: ui-mockup, precise homepage redesign based on the supplied original.
Input image 1 is the actual previous XJTU Launcher home reference to edit. Produce a carefully polished, realistic full-bleed 3:2 landscape desktop-app screenshot of the redesigned HOME ONLY. Deliver one flat front-facing high-resolution window interior. No device, framing, legends or callouts. Keep the distinctive scattered, center-weighted floating composition in the reference, including open space between objects, and give it a precise, airy visual rhythm. Keep the central hero at the screen center. Cluster spans about 78% of screen width and 80% height, all elements plainly visible with safe margins. No connected panels, no permanent sidebar or header, no grid of identical rectangles.
Light color treatment: luminous cool ivory white canvas, quiet airy space, extremely subtle broad out-of-focus mint light bottom left and sky blue bottom right, a hint of warm butter at the top. Replace the gray cast of the old background with clear daylight. Frosted milky-white translucent superellipse cards, single thin white rim, soft low-opacity diffused contact shadows, subtle corner highlights. Crisp dark slate type, bright royal blue accent. Carefully typeset all Simplified Chinese text EXACTLY in the following layout using PingFang SC, medium weight, readable. No decorative extra text, no version numbers.
CENTER forms the primary column. At the top keep a wide short inset art postcard in a white rim, a charming clean detailed screen-printed vector illustration of XJTU's cherry blossom avenue with pink branches framing a pale blue sky, tiny petals, distant blue campus roofs and a slender blue landmark sculpture, without text. Below it, a larger standalone white frosted card with a personable softly illustrated circular portrait of a fully clothed dark haired university student wearing a blue sweatshirt, a halo and white ring. Centered under it in bold two lines, '下午好' then '林同学' in blue. Beneath this card a row of FIVE unboxed, fine luminous saturated rounded-square application icons with white glyphs, each with its short dark label printed BELOW it. In order: blue calendar '课程表', orange check-list '待办', pink drive '思源网盘', turquoise calendar check '预约中心', golden yellow books '资料库'. No surrounding dock plate. Underneath a slim short separate glass capsule with blue graduation cap, '第 14 周', slim filled blue progress bar, circular refresh glyph.
LEFT midway, keep the compact detached nav card from the reference, NOT a sidebar. First line small blue X icon and 'XJTU Launcher'. Under that, highlight a single spacious white rounded row with a blue 3x3 app grid icon on left, blue text '全部功能' and a chevron on right, obvious primary entrance, no sheet open. Underneath, four short left-aligned elegant rows, thin individual icons and text '畅行校园', '社区广场', '工作台', '个人画像'. Bottom small aligned icon-only puzzle piece and gear buttons. Lower LEFT a smaller detached card titled '最近待办', orange clipboard icon, bold '操作系统实验', smaller '今天 23:59 截止'. The deadline uses a restrained coral accent.
RIGHT upper: blue '问 Agent' pill with a four-point sparkle alongside TWO compact round white tool buttons, notification bell and sliders for editing. Beneath, separate white squircle housing with an inset gray blue seven-segment digital clock reading '16:26'. Below clock, keep the compact frosted MONTHLY calendar from input, header '2026 年 12 月' with left and right chevrons. Accurate small 7-column calendar, weekday header 一 二 三 四 五 六 日, December 2026 begins on Tuesday. Rows: blank 1 2 3 4 5 6 / 7 8 9 10 11 12 13 / 14 15 16 17 18 19 20 / 21 22 23 24 25 26 27 / 28 29 30 31. Highlight 10 in a blue rounded square, tiny blue and amber event dots under select dates. Underneath a distinct compact card, '今日日程', narrow blue mark followed by '计算机网络', then '东二楼 203 · 第 9–10 节'.
Prioritize legibility, graceful size differences, visual rhythm, easily scannable short text. Match the original staggered composition. Leave a breatheable strip of background between cards; keep the clock smaller than the calendar. Avoid oversize controls, tacky 3D gloss, neon, noise, nested boxes, gradients on text or busy clutter. No sketch marks, boilerplate, mockup captions or extra watermarks.
```

</details>

<details>
<summary>全部功能出图提示词</summary>

```text
Use case: ui-mockup, precise UI state edit.
Image 1 is the exact XJTU Launcher desktop HOME just designed. Keep this same screenshot as the underlying image, at identical scale and position, same original 1536×1024 landscape pixel framing. Show just ONE change: the '全部功能' launcher overlay opened over this home. This is a transient overview popover of the HOME. Do not design any other page. Keep the upper postcard, left, bottom and right portions of the existing home subtly visible and softly defocused behind the overlay with a light frosted scrim. Do not duplicate the underlying cards. The overlay is large enough to cover the center of the home. Do not make dark areas.
Overlay design: one beautifully minimal soft white glass sheet with a slender white rim, about 70% of the screen width and 74% height, centered, large continuous 38px radius, delicate floating shadows. Near-white mostly opaque fill on sheet for perfect text contrast. Navy ink. A precisely typeset desktop UI, crisp simplified Chinese using the same font, icon design quality and elegant minimal layout as the input. Small heading '全部功能' in bold at the upper left on same line as a well-proportioned sunken search field with a magnifier and placeholder '搜索功能' and circular X dismiss button at the upper right. No extra copy.
Below the header, a neat, airy 6-column by 3-row launcher. Exactly 3 groups, each group has a subdued small left-aligned heading and a SINGLE evenly-spaced horizontal row of exactly six icons with one centered short label underneath each, orderly alignment, distinct recognizable rounded-square colorful native app icons with fine white glyphs and short soft shadows. Icon size approximately 56px, never more than 45% of their column's width. Blue calendar, orange checkbox, pink drive, turquoise calendar check and golden books all repeat the same icons from the original dock. Use a restrained palette of cobalt, turquoise, lavender, coral, amber and steel blue. Allow plenty of negative space. Do not add cards, tiles or boxes behind the icons except the icons themselves. No badges, arrows, dots or footer. 
Group 1 heading '校园' and SIX labels left to right: '畅行校园' (route path), '课程表' (blue calendar), '待办' (orange check), '成绩' (bar graph), '预约中心' (teal calendar with check), '个人画像' (person outline).
Group 2 heading '工具与社区' and SIX labels: '工作台' (briefcase), '思源网盘' (pink cloud), '资料库' (gold books), '回放截取' (play symbol), '社区广场' (chat bubbles), 'Agent' (sparkles).
Group 3 heading '个人与设置' and SIX labels: '个人' (avatar), '校园账号' (ID card), '主页主题' (palette), 'Agent 设置' (sliders + sparkle), '插件中心' (puzzle piece), '应用设置' (steel gray gear).
Render all and only these labels, no numbers or invented menu items. Each row occupies exactly one horizontal line of six distinct icons, aligned with those above. Keep a consistent margin on all sides; no clipping or scrolling, no cursor or dev tools. Retain the six-column grid and high design fidelity, as a single professional complete app screenshot.
```

</details>
