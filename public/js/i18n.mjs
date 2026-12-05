// The site's languages: Russian, English, Chinese. A text is written in
// Russian where it's shown, `t('Карты')`, and is its own key: STRINGS
// gives it in the others (`{name}` a value put in). The language: the
// one picked (the top's switch; kept), else the browser's, else English.
// Picked: the page drawn again in it, nothing reloaded (`onLang`). The
// API is told it too (`X-Lang`: tags' names).

/** [code, the switch's label, its name]. */
export const LANGS = [['ru', 'RU', 'Русский'], ['en', 'EN', 'English'], ['zh', '中', '中文']]

/** Russian → [English, Chinese]. */
const STRINGS = {
    // The top.
    'Игры': ['Games', '游戏'],
    'Карты': ['Maps', '地图'],
    'Модели': ['Models', '模型'],
    'Текстуры': ['Textures', '贴图'],
    'Теги': ['Tags', '标签'],
    'Настройки': ['Settings', '设置'],
    'Язык': ['Language', '语言'],
    'Светлая': ['Light', '浅色'],
    'Как в системе': ['As the system', '跟随系统'],
    'Тёмная': ['Dark', '深色'],
    'Тема': ['Theme', '主题'],
    'Warcraft III: игры, карты, модели, текстуры.': ['Warcraft III: games, maps, models, textures.', '魔兽争霸 III：游戏、地图、模型、贴图。'],
    // The menu and the chat.
    'Меню': ['Menu', '菜单'],
    'Скрыть теги': ['Hide tags', '隐藏标签'],
    'Войдите, чтобы скрывать теги': ['Sign in to hide tags', '登录以隐藏标签'],
    'Не показываются посты со всеми тегами набора:': ['Posts with all the tags of a set aren’t shown:', '不显示含有某组全部标签的帖子：'],
    'Показывать снова': ['Show again', '重新显示'],
    'Тег…': ['Tag…', '标签…'],
    'Убрать': ['Remove', '移除'],
    'OK': ['OK', '确定'],
    'Посты, у которых есть все теги набора, не будут показываться в «Новом». Наборов может быть несколько.': ['Posts that have all the tags of the set won’t be shown in New. There can be several sets.', '含有该组全部标签的帖子将不在“最新”中显示。可以有多组。'],
    'Сузить поиск: добавьте тег.': ['Narrow the search: add a tag.', '缩小搜索：添加标签。'],
    '#{a} и #{b}: {n}': ['#{a} and #{b}: {n}', '#{a} 和 #{b}：{n}'],
    'Поиск карт…': ['Search maps…', '搜索地图…'],
    'Фильтры': ['Filters', '筛选'],
    'Игроков': ['Players', '玩家'],
    'Тип': ['Type', '类型'],
    'Любое': ['Any', '任意'],
    'Любой': ['Any', '任意'],
    'Мили': ['Melee', '对战'],
    'Свои силы': ['Custom forces', '自定义势力'],
    'Только хостящиеся': ['Hosted only', '仅显示正在开的'],
    'Хостится': ['Hosted', '正在开'],
    'Игр: {n}': ['Games: {n}', '游戏：{n}'],
    'Лобби {n}/{of}': ['Lobby {n}/{of}', '大厅 {n}/{of}'],
    'Идёт': ['Playing', '进行中'],
    'Не удалось получить список карт.': ['Couldn’t get the maps.', '无法获取地图列表。'],
    'Сейчас ничего не хостится. Игры создают в wc3-launcher.': ['Nothing is hosted now. Games are made in wc3-launcher.', '现在没有正在开的游戏。游戏在 wc3-launcher 中创建。'],
    'Чат': ['Chat', '聊天'],
    'Общий': ['Everyone', '公共'],
    'Карта: {name}': ['Map: {name}', '地图：{name}'],
    'Написать…': ['Say something…', '说点什么…'],
    'Отправить': ['Send', '发送'],
    'Войдите': ['Sign in', '登录'],
    'чтобы писать в чат.': ['to write in the chat.', '后即可聊天。'],
    'Пока тихо: напишите первым.': ['Quiet so far: say the first word.', '还没有消息：来说第一句吧。'],
    'Войдите, чтобы писать.': ['Sign in to write.', '登录后才能发言。'],
    'Не чаще строки в секунду.': ['One line a second at most.', '每秒最多一条。'],
    'Нет такой карты.': ['No such map.', '没有这张地图。'],
    // The account and the bell.
    'Войти через Discord': ['Sign in with Discord', '通过 Discord 登录'],
    'Моя страница': ['My page', '我的主页'],
    'Мои файлы': ['My files', '我的文件'],
    'Управление': ['Administration', '管理'],
    'Выйти': ['Sign out', '退出'],
    'Уведомления': ['Notifications', '通知'],
    'Уведомления: {n} новых': ['Notifications: {n} new', '通知：{n} 条新'],
    'Прочитать все': ['Mark all read', '全部已读'],
    '{who} ответил(а) вам: {what}': ['{who} answered you: {what}', '{who} 回复了你：{what}'],
    '{who} упомянул(а) вас в {what}': ['{who} mentioned you in {what}', '{who} 在 {what} 中提到了你'],
    'посте': ['a post', '帖子'],
    'Загрузка…': ['Loading…', '加载中…'],
    'Пока ничего: здесь будет, когда вам ответят или вас упомянут (@имя).': ['Nothing yet: it shows here when someone answers or mentions you (@name).', '暂无：有人回复或提到你（@名字）时会显示在这里。'],
    'Не удалось загрузить: {e}': ['Couldn’t load: {e}', '加载失败：{e}'],
    // Pages.
    'Новое': ['New', '最新'],
    'Не найдено': ['Not found', '未找到'],
    'Нет такой страницы': ['No such page', '没有这个页面'],
    'На главную': ['To the main page', '返回首页'],
    'Не удалось получить список игр.': ['Couldn’t get the games.', '无法获取游戏列表。'],
    'Сейчас никто не играет. Игры появятся здесь, когда их создадут в wc3-launcher.': ['Nobody is playing now. Games show here when they’re made in wc3-launcher.', '现在没有人在玩。在 wc3-launcher 中创建的游戏会显示在这里。'],
    // Users.
    'Нет такого пользователя': ['No such user', '没有这个用户'],
    'Он ещё не заходил на сайт, или имя другое.': ['They haven’t been to the site yet, or the name is another.', '该用户尚未访问本站，或名字不同。'],
    'на сайте с {date}': ['here since {date}', '{date} 加入'],
    'Профиль в Discord': ['Discord profile', 'Discord 个人资料'],
    'Посты': ['Posts', '帖子'],
    // Posts.
    'версия {v}': ['version {v}', '版本 {v}'],
    'Превью': ['Preview', '预览图'],
    'Миникарта': ['Minimap', '小地图'],
    'ответ на {n}': ['answers {n}', '回复 {n} 个'],
    'файлов: {n}': ['files: {n}', '文件：{n}'],
    'Ещё': ['More', '更多'],
    'Постов пока нет.': ['No posts yet.', '还没有帖子。'],
    'Новый пост': ['New post', '新帖子'],
    'Ответить': ['Reply', '回复'],
    'Удалить пост?': ['Delete the post?', '删除这个帖子？'],
    'Удалить': ['Delete', '删除'],
    'Нет такого поста': ['No such post', '没有这个帖子'],
    'Пост': ['Post', '帖子'],
    'Ответ на': ['An answer to', '回复的是'],
    'Ссылка на этот ответ': ['A link to this answer', '此回复的链接'],
    'Показать здесь': ['Show here', '在此显示'],
    // A post's JASS checked before it's sent (code.rs).
    'В коде JASS ошибки синтаксиса (так его читает плагин; имена не проверяются):': ['The JASS code has syntax errors (as the plugin reads it; names aren’t checked):', 'JASS 代码有语法错误（按插件的解析；不检查名称）：'],
    'строка {n}': ['line {n}', '第 {n} 行'],
    'Опубликовать как есть': ['Publish as it is', '照原样发布'],
    'Сохранить как есть': ['Save as it is', '照原样保存'],
    // A callout's kinds (md-dom.mjs).
    'Заметка': ['Note', '注意'],
    'Совет': ['Tip', '提示'],
    'Важно': ['Important', '重要'],
    'Внимание': ['Warning', '警告'],
    'Осторожно': ['Caution', '小心'],
    'Нет такого поста или заголовка в нём': ['No such post, or no such heading in it', '没有此帖子或其中没有此标题'],
    'Нет поста с таким названием': ['No post has this title', '没有此标题的帖子'],
    'Продолжить ветку ({n}) →': ['Continue the thread ({n}) →', '继续查看此分支（{n}）→'],
    'Свернуть': ['Fold', '收起'],
    'Развернуть ({n})': ['Unfold ({n})', '展开（{n}）'],
    'Обсуждение ({n})': ['Discussion ({n})', '讨论（{n}）'],
    'Ответов пока нет': ['No answers yet', '还没有回复'],
    'Показана только часть: дальше — по ссылкам на ответы.': ['Only a part is shown: the rest by the answers’ links.', '只显示了一部分：其余请通过回复的链接查看。'],
    'Чтобы писать, {link}.': ['To write, {link}.', '要发帖，请{link}。'],
    'войдите через Discord': ['sign in with Discord', '通过 Discord 登录'],
    'Загрузка {name}…': ['Uploading {name}…', '正在上传 {name}…'],
    'картинки': ['the image', '图片'],
    '{name}: {size}, а картинка — до {max}': ['{name}: {size}, and an image is up to {max}', '{name}：{size}，图片最大 {max}'],
    '{name}: {size}, а файл — до {max}': ['{name}: {size}, and a file is up to {max}', '{name}：{size}，文件最大 {max}'],
    'Не загружено: {e}': ['Not uploaded: {e}', '未上传：{e}'],
    'Ваш ответ': ['Your answer', '你的回复'],
    'Текст поста': ['The post’s text', '帖子内容'],
    'Пост — это текст (markdown как в Discord). Его поля — элементы в начале строки: ': ['A post is its text (markdown as in Discord). Its fields are elements at a line’s start: ', '帖子就是文本（与 Discord 相同的 markdown）。字段是行首的元素：'],
    'Заголовок': ['Title', '标题'],
    ' (у комментария не нужен), ': [' (a comment needs none), ', '（评论不需要），'],
    ' (через пробел, любое написание), ': [' (space-separated, any spelling), ', '（用空格分隔，任意写法），'],
    'id поста': ['post id', '帖子 id'],
    ' (файлы, перетащенные в текст, добавляются сюда сами), ': [' (files dropped into the text are added here), ', '（拖入文本的文件会自动添加到这里），'],
    'Имя': ['Name', '名字'],
    ' (кто сделал; известные авторы подсказываются). Ctrl+B, I, U; # и @ подсказывают.': [' (who made it; known authors are suggested). Ctrl+B, I, U; # and @ suggest.', '（制作者；会提示已知作者）。Ctrl+B、I、U；# 和 @ 会给出提示。'],
    'Файлы (или перетащите в текст)': ['Files (or drop them into the text)', '文件（或拖入文本）'],
    'Файлы и картинки (или перетащите и вставьте прямо в текст)': ['Files and images (or drop or paste them right into the text)', '文件和图片（或直接拖放、粘贴到文本中）'],
    'Опубликовать': ['Publish', '发布'],
    'Не опубликовано: {e}': ['Not published: {e}', '未发布：{e}'],
    'Всё на сайте находится по тегам. У тега есть названия на разных языках и другие написания, все они ведут к нему. Несколько тегов сразу: /t/model+asset.': ['Everything on the site is found by tags. A tag has names in several languages and other spellings, all leading to it. Several tags at once: /t/model+asset.', '站内一切都通过标签查找。标签有多种语言的名称和其他写法，都指向同一个标签。同时多个标签：/t/model+asset。'],
    'Тегов пока нет.': ['No tags yet.', '还没有标签。'],
    // Files.
    'МБ': ['MB', 'MB'],
    'КБ': ['KB', 'KB'],
    '{used} из {limit}': ['{used} of {limit}', '{used} / {limit}'],
    'не учитывается в лимите': ['not counted in the limit', '不计入限额'],
    'бот': ['bot', '机器人'],
    'Подключения': ['Connections', '连接'],
    'Ничего не подключено. VS Code: в расширении WarRaft «Войти на WarRaft»; ассистент (Claude, Cursor …): MCP-сервер {url}.': ['Nothing connected. VS Code: "Sign in to WarRaft" in the WarRaft extension; an assistant (Claude, Cursor …): the MCP server {url}.', '尚无连接。VS Code：在 WarRaft 扩展中“登录 WarRaft”；助手（Claude、Cursor …）：MCP 服务器 {url}。'],
    'Доступ к аккаунту': ['Account access', '账户访问'],
    'Ссылка неполная: начните подключение в ассистенте заново.': ['The link is incomplete: start connecting in the assistant again.', '链接不完整：请在助手中重新开始连接。'],
    '«{name}» просит доступ к аккаунту WarRaft. Сначала войдите.': ['"{name}" asks for access to your WarRaft account. Sign in first.', '“{name}”请求访问你的 WarRaft 账户。请先登录。'],
    'Готово: вернитесь в ассистента.': ['Done: go back to the assistant.', '完成：请返回助手。'],
    'Отказано.': ['Refused.', '已拒绝。'],
    '«{name}» просит действовать от имени {user}: читать, писать, править и удалять ваши посты, загружать картинки.': ['"{name}" asks to act as {user}: read, write, edit and delete your posts, upload pictures.', '“{name}”请求以 {user} 的身份操作：阅读、撰写、编辑和删除你的帖子，上传图片。'],
    'Имя приложение указало само. После разрешения вы вернётесь на {to}. Из ваших прав через него работают только отмеченные ниже (их можно поменять или отключить его в «Моих файлах»); права на файлы, лимиты и выдачу прав — никогда.': ['The app gave its name itself. Once allowed you go back to {to}. Of your rights only those ticked below work through it (change them, or disconnect it, in "My files"); rights over files, limits and giving rights never do.', '名称由应用自行提供。允许后你将返回 {to}。你的权限中只有下面勾选的会通过它生效（可在“我的文件”中更改或断开）；文件、限额和授予权限的权限永远不会。'],
    'Права через него:': ['Rights through it:', '通过它的权限：'],
    'Отказать': ['Refuse', '拒绝'],
    'Боты': ['Bots', '机器人'],
    'Имя бота': ['Bot name', '机器人名称'],
    'Создать': ['Create', '创建'],
    'Копировать': ['Copy', '复制'],
    'Новый токен': ['New token', '新令牌'],
    'Отозвать': ['Revoke', '撤销'],
    'токен отозван': ['token revoked', '令牌已撤销'],
    'токен с {from}, последний раз {last}': ['token since {from}, last used {last}', '令牌自 {from}，最后使用 {last}'],
    'Токен бота {name} — показывается один раз:': ['The token of {name}, shown once:', '{name} 的令牌，仅显示一次：'],
    'Пользователи без Discord: входят только токеном (ассистент, скрипт). Права — как у всех, сначала никаких. Токен показывается один раз; новый отзывает старый.': ['Users without Discord: they sign in by a token only (an assistant, a script). Rights as anyone\'s, none at first. A token is shown once; a new one revokes the old.', '没有 Discord 的用户：只能用令牌登录（助手、脚本）。权限与他人相同，起初没有。令牌只显示一次；新令牌会撤销旧令牌。'],
    'уже был на сайте: не учитывается': ['already on the site: not counted', '网站上已有：不计入'],
    'заменена новой версией: не учитывается в лимите, удалится {date}': ['replaced by a newer version: not counted in the limit, removed {date}', '已被新版本取代：不计入限额，将于 {date} 删除'],
    'заменила {v}': ['replaced {v}', '取代了 {v}'],
    'последняя версия {v}': ['the latest version {v}', '最新版本 {v}'],
    'Не учитывать в лимите владельца': ['Not counted in the owner’s limit', '不计入所有者的限额'],
    'вне лимита': ['outside the limit', '不计限额'],
    'Удалить {name}?': ['Delete {name}?', '删除 {name}？'],
    'Ссылки на него перестанут работать, посты его больше не покажут.': ['Its links will stop working, posts won\'t show it any more.', '它的链接将失效，帖子也不会再显示它。'],
    'Ответы на него останутся. Его можно восстановить 30 дней: «Мои файлы» → «Удалённые посты».': ['The replies to it stay. It can be restored for 30 days: “My files” → “Deleted posts”.', '对它的回复会保留。30 天内可以恢复：“我的文件” → “已删除的帖子”。'],
    'Отмена': ['Cancel', '取消'],
    'Авторы': ['Authors', '作者'],
    'Автор: ': ['Author: ', '作者：'],
    'Авторы: ': ['Authors: ', '作者：'],
    'На этом сайте': ['On this site', '本站主页'],
    'Написать: {email}': ['Write: {email}', '写信：{email}'],
    'Имя автора': ['An author\'s name', '作者名'],
    'Кто сделал то, что выложено (не обязательно тот, кто выложил): в посте <author>Имя</author>. Кто это и где его найти (Hive Workshop, XGM, этот сайт, e-mail), указывается на странице автора.': ['Who made what\'s posted (not necessarily who posted it): <author>Name</author> in a post. Who that is and where to find them (Hive Workshop, XGM, this site, an e-mail) is set on the author\'s page.', '发布内容的制作者（不一定是发布者）：在帖子中写 <author>名字</author>。此人是谁、在哪里能找到（Hive Workshop、XGM、本站、电子邮件），在作者页面上设置。'],
    'Другие имена (по одному в строке): как его пишут в постах': ['Other names (one a line): as posts write them', '其他名字（每行一个）：帖子中的写法'],
    'E-mail для связи': ['E-mail to write to', '联系邮箱'],
    'Пользователь сайта (только администратор)': ['The site\'s user (an admin only)', '本站用户（仅管理员）'],
    'Кто это': ['Who this is', '此人是谁'],
    'Изменить': ['Edit', '编辑'],
    'изменено': ['edited', '已编辑'],
    // A post's history (history.mjs).
    'История правок': ['Edit history', '编辑历史'],
    'История': ['History', '历史'],
    'создан': ['posted', '发布'],
    'правка': ['edit', '编辑'],
    'принято предложение': ['a proposal accepted', '采纳了建议'],
    'сайт: добавлен <map></map>': ['the site: <map></map> put in', '网站：加入了 <map></map>'],
    'возврат к версии {n}': ['back to version {n}', '恢复到版本 {n}'],
    'с этой версии ведётся история': ['the history starts here', '历史从此版本开始'],
    'текущая': ['current', '当前'],
    'Текст не изменился.': ['The text didn’t change.', '文本没有变化。'],
    'Версия {n}': ['Version {n}', '版本 {n}'],
    'по сравнению с {n}': ['against {n}', '与 {n} 相比'],
    'Вернуть эту версию': ['Put this version back', '恢复此版本'],
    'Пост изменился, пока вы смотрели: откройте историю заново.': ['The post changed while you looked: open its history again.', '帖子在您查看时已更改：请重新打开历史。'],
    'Текст целиком': ['Whole text', '完整文本'],
    'Изменения': ['Changes', '更改'],
    'Более ранние версии не сохранились: история ведётся с этой.': ['Earlier versions weren’t kept: the history starts with this one.', '更早的版本未保存：历史从此版本开始。'],
    'Пост удалён {when}. Он хранится до {until}, потом исчезнет вместе с историей.': ['The post was deleted {when}. It’s kept until {until}, then goes with its history.', '帖子已于 {when} 删除。保留至 {until}，之后连同历史一起消失。'],
    'Восстановить': ['Restore', '恢复'],
    'Удалённые посты': ['Deleted posts', '已删除的帖子'],
    'удалён {when}, исчезнет {until}': ['deleted {when}, gone {until}', '{when} 删除，{until} 消失'],
    'удалил {name}': ['deleted by {name}', '由 {name} 删除'],
    'Восстановлен: ': ['Restored: ', '已恢复：'],
    'Взять текущую': ['Take the current one', '采用当前版本'],
    'Сохранить мою поверх': ['Save mine over it', '用我的覆盖'],
    'Пост изменился, пока вы его правили (например, приняли предложение). Ваш текст не сохранён и остаётся в редакторе.': ['The post changed while you were editing it (a proposal accepted, say). Your text isn\'t saved and stays in the editor.', '在您编辑期间帖子已更改（例如某个提议被接受）。您的文本尚未保存，仍保留在编辑器中。'],
    'Текущая версия': ['The current version', '当前版本'],
    'автор: ': ['author: ', '作者：'],
    'убрать автора: ': ['remove the author: ', '移除作者：'],
    'Применить': ['Apply', '应用'],
    'Отвергнуть': ['Reject', '拒绝'],
    'Голос за': ['Vote for', '投赞成票'],
    'Голос против': ['Vote against', '投反对票'],
    'применил {name}': ['applied by {name}', '由 {name} 应用'],
    'отверг {name}': ['rejected by {name}', '由 {name} 拒绝'],
    'Журнал правок': ['Changes log', '修改日志'],
    'применил': ['applied', '应用了'],
    'отверг': ['rejected', '拒绝了'],
    'пост': ['the post', '帖子'],
    'предложил {name}': ['proposed by {name}', '由 {name} 提出'],
    'Предлагает изменить пост:': ['Proposes to change the post:', '提议修改帖子：'],
    'перевод {from} → {into}, блоков: {n}': ['translation {from} → {into}, units: {n}', '翻译 {from} → {into}，块：{n}'],
    'Текст перевода': ['The translation\'s text', '译文'],
    'часть ещё не переведена': ['some of it isn\'t translated yet', '部分尚未翻译'],
    'Перевести': ['Translate', '翻译'],
    'Предложить правку': ['Propose an edit', '提议修改'],
    'Нативы': ['Natives', '原生函数'],
    'Скопировать': ['Copy', '复制'],
    'Закрыть': ['Close', '关闭'],
    'Скопировано': ['Copied', '已复制'],
    'Во весь экран': ['Full screen', '全屏'],
    'Имя натива': ['A native\'s name', '原生函数名称'],
    'Имя: CreateUnit, Group…': ['A name: CreateUnit, Group…', '名称：CreateUnit、Group…'],
    'Функции, типы и нативки JASS: у каждой свой пост, который можно дополнить, перевести или обсудить. Имена в коде на сайте ведут сюда.': ['JASS functions, types and natives: each has its post, to add to, translate or discuss. Names in code on the site lead here.', 'JASS 函数、类型和原生函数：每个都有自己的帖子，可以补充、翻译或讨论。网站代码中的名称会链接到这里。'],
    'Ничего не нашлось.': ['Nothing found.', '未找到。'],
    'Параметр': ['Parameter', '参数'],
    'Баг': ['Bug', '错误'],
    'Патч': ['Patch', '补丁'],
    'Событие': ['Event', '事件'],
    'Асинхронно': ['Async', '异步'],
    'Чистая функция': ['Pure', '纯函数'],
    'Только common.ai': ['common.ai only', '仅限 common.ai'],
    'Где используется': ['Where it is used', '使用位置'],
    'ответ в ': ['an answer in ', '回复于 '],
    'обсуждении': ['a discussion', '讨论'],
    'Взять выбранное': ['Take the picked', '采用所选'],
    'Взять всё': ['Take all', '全部采用'],
    'Взято в форму правки: {n}': ['Taken into the edit: {n}', '已放入编辑：{n}'],
    'не легло (там уже изменено): {n}': ["didn't fit (changed there since): {n}", '无法放入（此处已更改）：{n}'],
    'взято изменений: {n}': ['changes taken: {n}', '已采用的修改：{n}'],
    'из предложений: {names}': ['from proposals: {names}', '来自提议：{names}'],
    'Щёлкните изменения, чтобы выбрать, и возьмите их в правку поста: можно собрать текст из нескольких предложений.': ['Click changes to pick them, then take them into the post\'s edit: the text can be put together from several proposals.', '点击修改进行选择，然后放入帖子的编辑中：可以从多个提议中组合文本。'],
    'добавлен автор ': ['author added: ', '添加作者：'],
    'убран автор ': ['author removed: ', '移除作者：'],
    'Авторов меняет только опубликовавший: возвращены {back}; не добавлены {gone}.': ['Only the poster changes the authors: put back {back}; not added {gone}.', '只有发布者可以更改作者：已恢复 {back}；未添加 {gone}。'],
    'правка текста (версия {n})': ['an edit of the text (version {n})', '文本修改（版本 {n}）'],
    'Языки, на которых я читаю': ['Languages I read', '我阅读的语言'],
    'по порядку, через запятую': ['in order, comma-separated', '按顺序，用逗号分隔'],
    'Переведённые части постов показываются на первом из них, на котором есть перевод. Пусто — языки браузера.': ['Translated parts of posts are shown in the first of them they\'re translated into. Empty: the browser\'s languages.', '帖子已翻译的部分以其中第一个有译文的语言显示。留空：使用浏览器的语言。'],
    'С ': ['From ', '从 '],
    ' на ': [' into ', ' 译为 '],
    'Переведите блоки, которые знаете, остальные оставьте как есть. Код, ссылки, формулы и @слова не меняются.': ['Translate the parts you know, leave the rest as it is. Code, links, formulas and @words stay as they are.', '翻译你会的部分，其余保持原样。代码、链接、公式和 @词 不变。'],
    'В ответе можно предложить правку поста, на который отвечаете: ': ['An answer can propose changes to the post it answers: ', '回复可以对所回复的帖子提出修改：'],
    ' — за них голосуют, решает автор поста или модератор.': [' — voted on; the post\'s author or a moderator decides.', ' —— 大家投票，由帖子作者或版主决定。'],
    'Удалять чужие посты': ['Delete others\' posts', '删除他人的帖子'],
    'Теги и предложения тегов': ['Tags and tag proposals', '标签与标签提议'],
    'Авторы и предложения авторов': ['Authors and author proposals', '作者与作者提议'],
    'Правки чужих постов': ['Edits of others\' posts', '他人帖子的修改'],
    'Переводы чужих постов': ['Translations of others\' posts', '他人帖子的翻译'],
    'Чужие файлы': ['Others\' files', '他人的文件'],
    'Лимиты загрузки': ['Upload limits', '上传限制'],
    'Права — по действиям, каждое отдельно. Суперадмин выдаёт их любому и в любой момент, себе тоже; с правом «Выдавать права» — тем, у кого этого права нет. Каждая выдача и снятие записываются в журнал.': ['Rights are actions, each on its own. A superadmin gives them to anyone at any time, themselves too; with the right "Give rights", to those who don\'t have it. Every right given or taken is logged.', '权限按操作划分，各自独立。超级管理员可随时授予任何人（包括自己）；拥有“授予权限”的人只能授予没有该权限的人。每次授予和撤销都会记入日志。'],
    'Выдавать права': ['Give rights', '授予权限'],
    'Журнал прав': ['Rights log', '权限日志'],
    'Пока пусто.': ['Nothing yet.', '暂无内容。'],
    'суперадмин': ['superadmin', '超级管理员'],
    'Не сохранено: {e}': ['Not saved: {e}', '未保存：{e}'],
    'Указать, кто это': ['Say who this is', '说明此人是谁'],
    'постов: {n}': ['posts: {n}', '帖子：{n}'],
    'ещё: {names}': ['also: {names}', '又名：{names}'],
    'этот сайт': ['this site', '本站'],
    'Никого не нашлось.': ['No one found.', '没有找到。'],
    'Нет такого автора': ['No such author', '没有这个作者'],
    'Все авторы': ['All authors', '所有作者'],
    'Также: {names}': ['Also: {names}', '又名：{names}'],
    'Работы': ['Works', '作品'],
    'Расширение WarRaft для VS Code: карты, публикация': ['The WarRaft extension for VS Code: maps, publishing', 'VS Code 的 WarRaft 扩展：地图、发布'],
    'Лаунчер': ['Launcher', '启动器'],
    'Лаунчер WarRaft: игры сайта, лобби, чат — macOS, Windows, Linux': ["WarRaft's launcher: the site's games, lobby, chat — macOS, Windows, Linux", 'WarRaft 启动器：网站的游戏、大厅、聊天 — macOS、Windows、Linux'],
    'заменена версией {v}': ['replaced by version {v}', '已被版本 {v} 取代'],
    'Войдите через Discord': ['Sign in with Discord', '通过 Discord 登录'],
    ', чтобы видеть свои файлы.': [' to see your files.', '以查看你的文件。'],
    'Карты, модели и прочее загружаются из VS Code (расширение WarRaft: «Опубликовать на WarRaft»), картинки — в постах. Файл до {file}, картинка до {image}.': ['Maps, models and the rest are uploaded from VS Code (the WarRaft extension: “Publish to WarRaft”), images in posts. A file up to {file}, an image up to {image}.', '地图、模型等从 VS Code 上传（WarRaft 扩展：“Publish to WarRaft”），图片在帖子中上传。文件最大 {file}，图片最大 {image}。'],
    'Файлов пока нет.': ['No files yet.', '还没有文件。'],
    'с {from}, бессрочно; последний раз {last}': ['since {from}, no expiry; last used {last}', '自 {from} 起，永久有效；最近使用 {last}'],
    'Отключить': ['Disconnect', '断开'],
    'Вход из VS Code': ['Signing in from VS Code', '从 VS Code 登录'],
    'Ссылка неполная: начните вход из VS Code заново.': ['The link is incomplete: start signing in from VS Code again.', '链接不完整：请从 VS Code 重新开始登录。'],
    'Разрешить VS Code (расширение WarRaft) публиковать файлы и посты от имени {name}? Отключить можно в «Моих файлах».': ['Allow VS Code (the WarRaft extension) to publish files and posts as {name}? It can be disconnected in “My files”.', '允许 VS Code（WarRaft 扩展）以 {name} 的身份发布文件和帖子吗？可以在“我的文件”中断开。'],
    'Готово: вернитесь в VS Code.': ['Done: go back to VS Code.', '完成：请返回 VS Code。'],
    'Разрешить': ['Allow', '允许'],
    // Administration.
    'Здесь ничего нет для вас.': ['Nothing here for you.', '这里没有你可用的内容。'],
    'Пользователи': ['Users', '用户'],
    'Названия по языкам (ru, en, uk ...), другие написания через запятую. Тег, который пишут иначе, объединяется с основным: его посты переходят к основному.': ['Names by language (ru, en, zh ...), other spellings comma-separated. A tag written otherwise is merged into the main one: its posts go to it.', '按语言的名称（ru、en、zh ...），其他写法用逗号分隔。其他写法的标签会合并到主标签：其帖子转到主标签。'],
    'создан постом ({lang})': ['made by a post ({lang})', '由帖子创建（{lang}）'],
    'тег сайта': ['the site’s tag', '站点标签'],
    'Названия': ['Names', '名称'],
    'Написания': ['Spellings', '写法'],
    'Объединить с': ['Merge into', '合并到'],
    'тег': ['tag', '标签'],
    'Сохранить': ['Save', '保存'],
    '#{a} объединён с #{b}': ['#{a} merged into #{b}', '#{a} 已合并到 #{b}'],
    'Сохранено': ['Saved', '已保存'],
    'Лимиты загрузки': ['Upload limits', '上传限额'],
    'Сервер занят:': ['The server’s used:', '服务器已用：'],
    'На пользователя, МБ': ['A user, MB', '每个用户，MB'],
    'Всего на сервере, МБ': ['The server in all, MB', '服务器总计，MB'],
    'Файл, МБ (до 100)': ['A file, MB (up to 100)', '单个文件，MB（最多 100）'],
    'Картинка, МБ (до 100)': ['An image, MB (up to 100)', '单张图片，MB（最多 100）'],
    // The theme's page.
    'Фон': ['Background', '背景'],
    'Акцент (ссылки)': ['Accent (links)', '强调色（链接）'],
    'Светлой темы': ['The light theme’s', '浅色主题'],
    'Тёмной темы': ['The dark theme’s', '深色主题'],
    'Цвета по умолчанию': ['Default colours', '默认颜色'],
    'Остальные цвета сайта выводятся из фона и акцента, так что текст читается при любом выборе.': ['The site’s other colours come from the background and the accent, so the text reads whatever you pick.', '站点的其他颜色都由背景和强调色推导，所以无论怎么选，文字都清晰可读。'],
}

const KEY = 'lang'

/** The language: picked, else the browser's (Ukrainian and Belarusian read Russian), else English. */
function initial() {
    const kept = localStorage.getItem(KEY)
    if (LANGS.some(([c]) => c === kept)) return kept
    for (const l of navigator.languages ?? [navigator.language]) {
        const c = l.slice(0, 2).toLowerCase()
        if (c === 'ru' || c === 'uk' || c === 'be') return 'ru'
        if (c === 'zh') return 'zh'
        if (c === 'en') return 'en'
    }
    return 'en'
}

export let lang = initial()
document.documentElement.lang = lang

/** `ru` in the page's language, `{name}`s from `values`. */
export function t(ru, values = {}) {
    const i = lang === 'en' ? 0 : lang === 'zh' ? 1 : -1
    const s = i < 0 ? ru : STRINGS[ru]?.[i] ?? ru
    return s.replace(/\{(\w+)\}/g, (m, k) => (k in values ? String(values[k]) : m))
}

/** Dates and numbers' locale. */
export const locale = () => (lang === 'zh' ? 'zh-CN' : lang)

const listeners = new Set()

/** `f` called when the language changes. */
export function onLang(f) {
    listeners.add(f)
    return () => listeners.delete(f)
}

/** The language changed: kept, and everything shown in it. */
export function setLang(l) {
    if (l === lang || !LANGS.some(([c]) => c === l)) return
    lang = l
    localStorage.setItem(KEY, l)
    document.documentElement.lang = l
    for (const f of listeners) f(l)
}

/** The page's own HTML (the top): `data-t` its text, `data-t-tip` its tooltip and label, in the language. */
export function translateStatic(root = document) {
    for (const el of root.querySelectorAll('[data-t]')) el.textContent = t(el.dataset.t)
    for (const el of root.querySelectorAll('[data-t-tip]')) {
        el.dataset.tip = t(el.dataset.tTip)
        if (el.hasAttribute('aria-label')) el.setAttribute('aria-label', t(el.dataset.tTip))
    }
    document.querySelector('meta[name=description]')?.setAttribute('content', t('Warcraft III: игры, карты, модели, текстуры.'))
}
