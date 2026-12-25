import { host, Image, mount, signal, Text, View } from "nsh";

type Frame = { src: string; width: number; height: number; pause: number };

function Preview() {
  const frame = signal(host.params as Frame);
  host.on("frame", (value: unknown) => frame.set(value as Frame));
  return (
    <View class="flex-1 bg-[#111a29] p-3 gap-3">
      <View class="flex-row items-center justify-between">
        <View class="gap-1">
          <Text class="text-sm font-semibold text-white">长截图预览</Text>
          <Text class="text-xs text-[#bac7db]">拼接完成后会复制到剪贴板</Text>
        </View>
        <View class="rounded-full bg-[#193b44] px-3 py-1">
          <Text class="text-xs font-semibold text-[#51eed1]">
            {frame().width + " × " + frame().height}
          </Text>
        </View>
      </View>
      <View class="flex-1 rounded-xl border border-[#2b3a52] bg-[#0d1420] p-2">
        {frame().src ? (
          <Image
            src={frame().src}
            accessibilityLabel="长截图拼接预览"
            class="flex-1 w-full object-contain"
            style={{ objectPosition: "center bottom" }}
          />
        ) : (
          <View class="flex-1 items-center justify-center gap-2">
            <Text class="text-sm font-semibold text-[#bac7db]">
              正在等待首帧
            </Text>
            <Text class="text-xs text-[#7f8da6]">请继续滚动页面</Text>
          </View>
        )}
      </View>
      <View class="bg-[#51eed1] h-[2px]" />
      <View class="flex-row items-center justify-between">
        <Text class="text-xs text-white">左键完成</Text>
        <Text class="text-xs text-[#bac7db]">
          右键取消 · {"停顿 " + frame().pause + " 秒完成"}
        </Text>
      </View>
    </View>
  );
}
mount(Preview);
