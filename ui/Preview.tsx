import {host, Image, mount, signal, Text, View} from "nsh";

type Frame = { src: string; width: number; height: number; pause: number };
function Preview() {
  const frame = signal(host.params as Frame);
  host.on("frame", value => frame.set(value as Frame));
  return <View class="flex-1 bg-[#111a29] p-2 gap-1">
    <Text class="text-xs font-semibold text-[#51eed1] text-center">
      {frame().width + " × " + frame().height}
    </Text>
    <Image src={frame().src} class="flex-1 w-full object-contain" style={{objectPosition:"center bottom"}} />
    <View class="bg-[#51eed1] h-[2px]" />
    <Text class="text-xs text-center text-white">左键完成 · 右键取消</Text>
    <Text class="text-xs text-center text-[#bac7db]">{"停顿 " + frame().pause + " 秒完成"}</Text>
  </View>;
}
mount(Preview);
