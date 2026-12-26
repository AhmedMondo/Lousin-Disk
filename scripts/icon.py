from PIL import Image,ImageDraw
from pathlib import Path
out=Path('src-tauri/icons')
out.mkdir(exist_ok=True)
im=Image.new('RGBA',(1024,1024))
p=ImageDraw.Draw(im)
p.rounded_rectangle((12,12,1012,1012),222,fill='#16192b')
for a,b,c in [(132,268,'#7c6cff'),(275,354,'#38bdf8'),(1,79,'#34d399')]:
 p.arc((132,132,892,892),a,b,fill=c,width=136)
p.line([(490,378),(490,588),(674,588)],fill='white',width=99,joint='curve')
im.resize((256,256),Image.Resampling.LANCZOS).save(out/'icon.ico',sizes=[(i,i) for i in [16,24,32,48,64,128,256]])
im.resize((128,128),Image.Resampling.LANCZOS).save(out/'icon.png')
im.resize((128,128),Image.Resampling.LANCZOS).save('src/icon.png')
