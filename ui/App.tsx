import { host, Image, mount, Scroll, signal, Text, View } from "nsh";
import { Button, ShortcutInput, Switch } from "nsh/base";

type Preferences = {
  directory: string; notifications: boolean; auto_save: boolean; tray_capture: boolean;
  delay: number; magnifier: boolean; snap: boolean; decoration: boolean; cursor: boolean;
  ink: number; weight: number; opacity: number; zoom: number; language: string;
  scroll_pause: number; scroll_interval: number;
};
type Settings = { preferences: Preferences; shortcuts: string[] };
const params = host.params as {
  settings: Settings; defaults: Settings; logo: string; version: string; tray: boolean;
  shortcuts: { label: string; description: string }[];
};
const draft = signal(params.settings);
const page = signal(0);
const message = signal("");
const warning = signal("");
const saving = signal(false);
const names = ["通用", "截图与标注", "贴图与识别", "长截图", "快捷键"];
const colors = ["#ff525d","#ffb832","#1bd79a","#3994ff","#a97aff","#fafafa","#121826"];
const prefs = () => draft().preferences;
host.on("shortcuts", value => warning.set(String(value)));

function change(key: keyof Preferences, value: string | number | boolean) {
  draft.set({ ...draft(), preferences: { ...prefs(), [key]: value } });
  message.set("有未保存的修改");
}
async function save() {
  const submitted = draft();
  saving.set(true);
  try {
    const result = await host.call("save", submitted) as {settings: Settings; warning: string};
    warning.set(result.warning);
    if (submitted === draft()) {
      draft.set(result.settings);
      message.set("设置已保存");
    }
  } catch (e) {
    message.set((e as Error).message);
  } finally {
    saving.set(false);
  }
}
async function chooseFolder() {
  const path = await host.call("directory") as string | null;
  if (path) change("directory", path);
}
function launch(command: string) {
  host.call("launch", command).catch(e => message.set(e.message));
}

const row = "flex-row items-center justify-between gap-3 min-h-[62px] border-b border-[#edf0f6]";
const label = "text-sm font-medium text-[#202943]";
const quiet = "text-xs text-[#64748b]";
const chip = "px-3 h-8 rounded-lg items-center justify-center hover:bg-[#e6e8fb]";
const active = "bg-[#e7e7ff] text-[#4338ca]";

function Toggle(props: { title: string; field: keyof Preferences }) {
  return <View class={row}>
    <Text class={label}>{props.title}</Text>
    <Switch testID={props.field} accessibilityLabel={props.title} checked={!!prefs()[props.field]}
      onChange={({checked}) => change(props.field, checked)}
      trackClass="w-11 h-6 p-[3px] rounded-full bg-[#c8cfdd] checked:bg-[#5145ee]"
      thumbClass="w-[18px] h-[18px] bg-white rounded-full checked:translate-x-5" />
  </View>;
}
function Choice(props: { title: string; field: keyof Preferences; options: (number|string)[]; labels?: string[]; unit?: string }) {
  return <View class={row}>
    <Text class={label}>{props.title}</Text>
    <View class="flex-row rounded-xl bg-[#f4f5fa] p-1">
      {props.options.map((value, i) =>
        <Button class={chip + (prefs()[props.field] === value ? " " + active : "")}
          onPress={() => change(props.field, value)}>
          <Text class={prefs()[props.field] === value ? "text-xs font-semibold text-[#4338ca]" : quiet}>
            {props.labels?.[i] ?? String(value) + (props.unit ?? "")}
          </Text>
        </Button>)}
    </View>
  </View>;
}
function General() {
  return <View>
    <View class={row}>
      <View class="flex-1 gap-1">
        <Text class={label}>截图保存目录</Text>
        <Text class={quiet}>{prefs().directory || "系统图片目录 / NuxShot"}</Text>
      </View>
      <Button class={chip} onPress={() => change("directory", "")}><Text class={quiet}>默认</Text></Button>
      <Button class={chip + " bg-[#eef0ff]"} onPress={chooseFolder}><Text class="text-sm text-[#4338ca]">选择目录</Text></Button>
    </View>
    <Toggle field="auto_save" title="复制图片时同时保存 PNG" />
    <Toggle field="notifications" title="显示保存与识别成功通知" />
    <Toggle field="tray_capture" title="左键点击托盘直接截图" />
    <Choice title="延迟截图" field="delay" options={[1,3,5,10]} unit=" 秒" />
    <Button class={chip + " self-start mt-4 bg-[#f4f5fa]"} onPress={() => launch("pictures")}>
      <Text class={label}>打开已保存的截图</Text>
    </Button>
  </View>;
}
function Capture() {
  return <View>
    <Toggle title="框选时显示放大镜" field="magnifier" />
    <Toggle title="单击自动吸附选区" field="snap" />
    <Toggle title="包含鼠标指针（KWin，长截图除外）" field="cursor" />
    <Toggle title="截取活动窗口时保留边框（KWin）" field="decoration" />
    <View class={row}>
      <Text class={label}>默认标注颜色</Text>
      <View class="flex-row gap-2">
        {colors.map((color, i) => <Button accessibilityLabel={color}
          class="rounded-full p-[3px] border-2" style={{borderColor: prefs().ink === i ? "#5145ee" : "#edf0f6"}}
          onPress={() => change("ink",i)}>
          <View class="w-5 h-5 rounded-full" style={{backgroundColor:color}} />
        </Button>)}
      </View>
    </View>
    <Choice title="默认线宽" field="weight" options={[1,2,3,5,8,12]} unit=" px" />
  </View>;
}
function Pin() {
  return <View>
    <Choice title="贴图初始缩放" field="zoom" options={[50,75,100,125,150]} unit="%" />
    <Choice title="贴图不透明度" field="opacity" options={[40,60,80,100]} unit="%" />
    <Choice title="文字识别语言" field="language" options={["auto","chi_sim","chi_tra","eng"]}
      labels={["自动","简体中文","繁体中文","英语"]} />
    <Text class={quiet + " mt-4"}>自动模式使用本机已安装的中英文 Tesseract 语言包。</Text>
  </View>;
}
function LongShot() {
  return <View>
    <Choice title="停止滚动后完成" field="scroll_pause" options={[2,3,5,8]} unit=" 秒" />
    <Choice title="采样间隔" field="scroll_interval" options={[60,80,120,200]} unit=" ms" />
    <Text class={quiet + " mt-4"}>框选后点击工具栏的长截图，缓慢向下滚动。预览显示拼接末尾，左键完成，右键取消。</Text>
  </View>;
}
function Shortcuts() {
  return <View>
    {params.shortcuts.map((action,i) => <View class={row}>
      <View class="gap-1 flex-1">
        <Text class={label}>{action.label}</Text>
        <Text class={quiet}>{action.description}</Text>
      </View>
      <ShortcutInput testID={"shortcut-" + i} accessibilityLabel={action.label} value={draft().shortcuts[i]}
        class="w-[184px] h-10 rounded-lg border border-[#dfe4f2] bg-[#f7f8fd] items-center justify-center text-sm text-[#27335a] focus:border-[#5145ee]"
        placeholder="未设置" onChange={({value}) => {
          const shortcuts = draft().shortcuts.slice();
          shortcuts[i] = value;
          draft.set({...draft(),shortcuts});
          message.set("有未保存的修改");
        }} />
    </View>)}
    <Text class={quiet + " mt-4"}>点击按键框录制组合键，Esc 取消，Backspace 清除。</Text>
    <Button class={chip + " self-start mt-3 bg-[#f4f5fa]"} onPress={() => launch("kde")}>
      <Text class={label}>KDE 系统快捷键</Text>
    </Button>
  </View>;
}
function App() {
  return <View class="flex-1 flex-row bg-[#f6f7fb]">
    <View class="w-[192px] bg-white p-5 gap-2 border-r border-[#e6e9f2]">
      <View class="flex-row items-center gap-3 mt-2 mb-6">
        <Image src={params.logo} class="w-10 h-10" />
        <Text class="font-bold text-xl text-[#202943]">NuxShot</Text>
      </View>
      {names.map((name,i) => <Button testID={"page-"+i}
        class={"h-11 justify-center rounded-xl px-4 hover:bg-[#f1f3fb] " + (page()===i ? active : "")}
        onPress={() => page.set(i)}>
        <Text class={page()===i ? "text-sm font-semibold text-[#4338ca]" : "text-sm text-[#475569]"}>{name}</Text>
      </Button>)}
      <View class="flex-1" />
      <Text class={quiet}>{params.tray ? "关闭窗口后驻留托盘" : "当前桌面托盘不可用"}</Text>
      <Text class={quiet}>{"NuxShot  " + params.version}</Text>
    </View>
    <View class="flex-1 p-6 gap-4">
      <View class="flex-row items-center gap-2">
        {["区域截图","全屏","活动窗口","延迟截图","贴图"].map((title,i) =>
          <Button class={"flex-1 h-10 items-center justify-center rounded-xl active:opacity-70 " +
            (i===0 ? "bg-[#5145ee] hover:bg-[#4338ca]" : "bg-[#e9ecf6] hover:bg-[#dfe3f2]")}
            onPress={() => launch(["capture","full","window","delay","pin"][i])}>
            <Text class={i===0 ? "text-sm font-semibold text-white" : label}>{title}</Text>
          </Button>)}
      </View>
      <Text class="text-xl font-bold text-[#172033] mt-2">{names[page()]}</Text>
      <Scroll class="flex-1 bg-white rounded-2xl border border-[#e6e9f2]" contentStyle={{padding:18}}>
        {page()===0 ? <General/> : page()===1 ? <Capture/> : page()===2 ? <Pin/> : page()===3 ? <LongShot/> : <Shortcuts/>}
      </Scroll>
      {warning() ? <Text class="text-xs text-[#b45309]">{warning()}</Text> : null}
      <View class="flex-row items-center gap-2">
        <Text class={quiet+" flex-1"}>{message()}</Text>
        <Button class={chip} onPress={() => {
          draft.set(params.defaults);
          message.set("已恢复所有默认值，保存后生效");
        }}><Text class={quiet}>恢复全部默认</Text></Button>
        <Button testID="settings-save" disabled={saving()} onPress={save}
          class="h-10 px-5 rounded-xl justify-center bg-[#5145ee] hover:bg-[#4338ca] disabled:opacity-50">
          <Text class="text-sm font-semibold text-white">{saving() ? "保存中…" : "保存并应用"}</Text>
        </Button>
      </View>
    </View>
  </View>;
}
mount(App);
