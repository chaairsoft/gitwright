# myworkflow

تطبيق سطح مكتب **Agent-first** لسير عمل Git: تصف ما تريده بالكلام، فيُحوّله النموذج إلى **خطة
منظمة قابلة للمراجعة**، وبعد موافقتك تُنفَّذ على Git الحقيقي.

> **الفكرة الجوهرية:** النموذج لا يكتب أوامر شل. يكتب JSON مطابقًا لمخطّط مغلق، فيستحيل
> بنيويًا أن ينفّذ شيئًا لم نوافق عليه.

مبني بـ **Tauri 2 + Rust + React + TypeScript + Tailwind + shadcn/ui**، ويعمل مع أي مزوّد
متوافق مع OpenAI API (بوابة opencode، OpenAI، OpenRouter، أو نموذج محلي).

---

## ما هو منجَز في هذه النسخة (MVP)

| الميزة | الحالة |
|---|---|
| فتح مستودع، قراءة الحالة (porcelain v2) | ✅ |
| عرض الفروق (diff) مع أرقام الأسطر وألوان | ✅ |
| Stage / Unstage لكل ملف أو للكل | ✅ |
| Commit + توليد رسالة Conventional Commits بالذكاء الاصطناعي | ✅ |
| إنشاء/تبديل/حذف الفروع | ✅ |
| Push / Pull (ff-only) | ✅ |
| حماية `main` / `master` من الـ commit المباشر | ✅ |
| لوحة Agent: طلب بلغة طبيعية → خطة → موافقة → تنفيذ | ✅ |
| سجل تدقيق (stderr/stdout عبر رسائل الأخطاء + سجل الخطة) | جزئي |
| PR / Merge / Release | ⏳ المرحلة التالية |
| حل التعارضات | ⏳ لاحقًا (خارج النطاق عمدًا) |

---

## التشغيل

المتطلبات: Node 20+، Rust 1.77+، Git 2.30+، ومكتبات Tauri على لينكس
(`webkit2gtk-4.1`, `gtk+-3.0`, `libsoup-3.0`).

```bash
npm install
npm run tauri dev        # وضع التطوير
npm run tauri build      # نسخة نهائية
```

اختبارات الطبقة الخلفية:

```bash
cd src-tauri && cargo test
```

هناك 8 اختبارات تغطي: تحليل `porcelain v2`، stage/commit/branch، رفض المسارات الخارجة
عن المستودع، رفض أسماء الفروع غير الصالحة، unstage دون فقدان الملف، وتنقيح الأسرار.

### معاينة الواجهة في المتصفح (بدون Tauri)

```bash
npm run dev     # ثم افتح http://localhost:1420
```

عند غياب جسر Tauri، تُثبَّت طبقة محاكاة (`src/lib/mock-bridge.ts`) تقدّم مستودعًا وهميًا
كامل الحالة، فتستطيع تطوير الواجهة ومراجعتها دون تشغيل نافذة سطح المكتب. هذه الطبقة
لا تدخل حزمة الإنتاج إطلاقًا (مُتحقَّق منه: `grep -c "mock bridge" dist/assets/*.js` = 0).

---

## الإعداد (Settings — `⌘,` / `Ctrl+,`)

| الحقل | مثال |
|---|---|
| API base URL | `https://api.openai.com/v1` · `https://openrouter.ai/api/v1` · بوابة opencode |
| Model | أي معرّف متوافق، مثل `gpt-4o-mini` أو نموذج رخيص لرسائل الكوميت |
| API key | يُخزَّن منفصلًا بصلاحيات `0600` |

يفترض التطبيق أن نقطة النهاية متوافقة مع:

```
POST {baseUrl}/chat/completions
Authorization: Bearer <key>
```

إن كانت بوابة opencode لديك تستخدم مسارًا مختلفًا، عدّل دالة `endpoint()` في
`src-tauri/src/llm.rs` فقط.

> **نصيحة تكلفة:** استخدم نموذجًا صغيرًا لرسائل الكوميت، وأقوى قليلًا للتخطيط.

---

## المعمارية

```
React (WebView)  ──invoke──▶  Rust commands  ──argv──▶  git
   │                              │
   │                              ├── reqwest (rustls) ──▶ LLM API
   └── لا وصول للشبكة            └── SQLite/JSON (settings, audit)
```

| الملف | الدور |
|---|---|
| `src-tauri/src/git.rs` | كل عمليات Git. argv فقط، بلا shell، مع تحقق من المسارات والـ refs |
| `src-tauri/src/agent.rs` | مخطّط الخطوات `PlannedStep`، الـ planner، المنفّذ، رسائل الكوميت |
| `src-tauri/src/llm.rs` | عميل OpenAI-compatible + تنظيف مخرجات النموذج |
| `src-tauri/src/settings.rs` | الإعدادات وملف الاعتماد |
| `src/lib/store.ts` | حالة الواجهة وكل العمليات غير المتزامنة |
| `src/components/` | الواجهة: Sidebar, Header, Changes, Diff, Composer, History, Agent |

---

## نموذج الأمان

هذا هو الجزء الذي يُميّز المشروع، فلا تخرج عنه:

1. **لا shell.** كل استدعاء هو `Command::new("git").args([...])`. لا `sh -c` أبدًا.
2. **مخطّط مغلق.** النموذج يختار من: `createBranch`, `switchBranch`, `commit`, `push`, `noop`.
   لا يوجد حقل يحمل أمرًا.
3. **موافقة بشرية.** لا شيء يُنفَّذ قبل زر *Run plan*، والخطة معروضة خطوة بخطوة.
4. **تحقق مزدوج.** `execute_plan` يعيد التحقق من كل خطوة في Rust؛ الواجهة غير موثوقة.
5. **حماية الفروع.** الـ commit المباشر على `main`/`master` يحتاج تأكيدًا صريحًا.
6. **رفض المسارات الخطرة.** `..` والمسارات المطلقة تُرفض قبل الوصول إلى Git.
7. **الحقن عبر المحتوى.** أسماء الملفات والفروق تُرسل بوسم «بيانات لا تعليمات»، والمخطّط
   المغلق يمنع أي أثر حتى لو نجح الحقن.
8. **تنقيح الأسرار.** قبل الإرسال للنموذج تُحذف الأسطر التي تشبه المفاتيح/كلمات المرور.
9. **المفتاح لا يعود للواجهة.** `apiKey` يُرسل فارغًا دائمًا؛ ملف الاعتماد `0600`.
10. **بلا `--no-verify`.** خطافات Git تعمل كما هي.

### ما يجب تحسينه قبل التوزيع

- نقل المفتاح إلى **OS keychain** (`keyring`) بدل ملف `0600` — حاليًا نتبع سلوك `gh` على لينكس.
- سجل تدقيق دائم في SQLite لكل أمر (argv، المدة، exit code، من وافق).
- توقيع الحزم (macOS notarization / Windows code signing).
- إعداد `updater` بمفاتيح توقيع.

---

## لماذا لا نستخدم libgit2 فقط؟

لأنها تتخلف عن Git الحقيقي في: hooks، credential helpers، LFS، submodules، merge strategies.
لذلك نستخدم `git` النظام عبر argv للكتابة، ويمكن إضافة `git2` لاحقًا لتسريع القراءة فقط.

---

## حدود النسخة الحالية (مقصودة)

- لا حل تعارضات، لا rebase، لا reset، لا force-push من الواجهة.
- لا PR/Merge/Release بعد — الطبقة التالية هي `RemoteProvider` عبر `gh` CLI.
- Push يعتمد على إعدادات Git لديك (SSH agent أو credential helper)؛ لا يدير التطبيق المصادقة.
- المسارات في Windows غير مختبرة بعد.

---

## الخطوة التالية (v1.1)

1. `RemoteProvider` trait + تنفيذ `gh` (`gh pr create --json`, `gh pr merge`, `gh release create`).
2. شاشة PRs داخل التطبيق (قائمة، تفاصيل، فتح في المتصفح).
3. سجل تدقيق SQLite + عرضه في الواجهة.
4. نقل المفتاح إلى keychain.
5. لوحة أوامر (`⌘K`) لسير العمل السريع.
