//! The 20-sentence trial texts: Turkish, Japanese, Chinese and Korean. Written for this spike
//! (Korean for y78ybh's IME matrix, typed on the 2-set keyboard, where each syllable's keys are
//! known).
//!
//! Japanese and Chinese sentences are stored as segments `surface:reading`, so a fake IME can
//! type the reading (hiragana / pinyin letters) and commit the surface text. A segment without
//! a colon is typed and committed as is (kana, punctuation, Latin).

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub surface: String,
    pub reading: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sentence {
    pub text: String,
    pub segments: Vec<Segment>,
}

fn parse(spec: &str) -> Sentence {
    let segments: Vec<Segment> = spec
        .split('|')
        .map(|seg| match seg.split_once(':') {
            Some((s, r)) => Segment {
                surface: s.to_string(),
                reading: r.to_string(),
            },
            None => Segment {
                surface: seg.to_string(),
                reading: seg.to_string(),
            },
        })
        .collect();
    Sentence {
        text: segments.iter().map(|s| s.surface.as_str()).collect(),
        segments,
    }
}

pub fn turkish() -> Vec<Sentence> {
    // Typed key by key: one segment, the whole sentence.
    TURKISH
        .iter()
        .map(|s| Sentence {
            text: (*s).to_string(),
            segments: vec![Segment {
                surface: (*s).to_string(),
                reading: (*s).to_string(),
            }],
        })
        .collect()
}

pub fn japanese() -> Vec<Sentence> {
    JAPANESE.iter().map(|s| parse(s)).collect()
}

pub fn chinese() -> Vec<Sentence> {
    CHINESE.iter().map(|s| parse(s)).collect()
}

pub fn korean() -> Vec<Sentence> {
    // Typed syllable by syllable: one segment, the whole sentence (as Turkish).
    KOREAN
        .iter()
        .map(|s| Sentence {
            text: (*s).to_string(),
            segments: vec![Segment {
                surface: (*s).to_string(),
                reading: (*s).to_string(),
            }],
        })
        .collect()
}

const TURKISH: [&str; 20] = [
    "İstanbul'da hava çok güzel.",
    "Işık ışığı, Iğdır'a gidiyor.",
    "Çocuklar bahçede şarkı söylüyor.",
    "Öğretmen öğrencilere ödev verdi.",
    "Yağmur yağarken şemsiyemi unuttum.",
    "Ağrı Dağı Türkiye'nin en yüksek dağıdır.",
    "Güneşli bir gün, çayımı içtim.",
    "Düşünceli bir yüzle pencereye baktı.",
    "Kütüphanede kitap okuyorum.",
    "ÇAĞRI MERKEZİ SAAT 09.00'DA AÇILIR.",
    "Iğdır ile İzmir arasında kaç kilometre var?",
    "Şimdi yeni bir yazılım geliştiriyoruz.",
    "Büyük ölçüde başarılı oldu.",
    "Çarşambayı perşembeye bağlayan gece.",
    "Hoş geldiniz, buyurun oturun.",
    "Dünyanın en güzel şehri İstanbul'dur.",
    "Ürünlerimizi çok seviyorsunuz, teşekkürler.",
    "Sığınak ışığı söndürdü.",
    "İyi akşamlar, görüşmek üzere!",
    "Gözlüklerini kırdığı için üzüldü.",
];

const JAPANESE: [&str; 20] = [
    "今日:きょう|は|いい|天気:てんき|ですね。",
    "私:わたし|は|東京:とうきょう|に|住:す|んでいます。",
    "吉野家:よしのや|で|牛丼:ぎゅうどん|を|食:た|べました。",
    "新幹線:しんかんせん|は|とても|速:はや|いです。",
    "お|茶:ちゃ|を|一杯:いっぱい|ください。",
    "「ありがとう」と|言:い|いました。",
    "ソフトウェア:そふとうぇあ|を|開発:かいはつ|しています。",
    "彼:かれ|は|𠮷野:よしの|さん|です。",
    "図書館:としょかん|で|本:ほん|を|借:か|りた。",
    "明日:あした|の|会議:かいぎ|は|午後:ごご|三時:さんじ|です。",
    "猫:ねこ|が|窓:まど|の|外:そと|を|見:み|ている。",
    "日本語:にほんご|を|勉強:べんきょう|中:ちゅう|です。",
    "コーヒー:こーひー|と|ケーキ:けーき|を|注文:ちゅうもん|した。",
    "雨:あめ|が|降:ふ|っている|ので|傘:かさ|を|持:も|っていく。",
    "駅:えき|まで|歩:ある|いて|十分:じゅっぷん|かかる。",
    "この|問題:もんだい|は|難:むずか|しい。",
    "ＡＩ|の|時代:じだい|が|来:き|た。",
    "桜:さくら|の|花:はな|が|咲:さ|いた。",
    "学校:がっこう|へ|行:い|きます。",
    "おはようございます、|田中:たなか|さん。",
];

const CHINESE: [&str; 20] = [
    "你好:nihao|，|世界:shijie|。",
    "今天:jintian|天气:tianqi|很好:henhao|。",
    "我:wo|喜欢:xihuan|吃:chi|北京烤鸭:beijingkaoya|。",
    "谢谢:xiexie|你:ni|的:de|帮助:bangzhu|。",
    "请:qing|问:wen|洗手间:xishoujian|在:zai|哪里:nali|？",
    "他:ta|在:zai|图书馆:tushuguan|看书:kanshu|。",
    "我们:women|明天:mingtian|去:qu|上海:shanghai|。",
    "软件:ruanjian|开发:kaifa|需要:xuyao|耐心:naixin|。",
    "这:zhe|个:ge|问题:wenti|很:hen|难:nan|。",
    "学习:xuexi|汉语:hanyu|很:hen|有趣:youqu|。",
    "妈妈:mama|做:zuo|的:de|饺子:jiaozi|最:zui|好吃:haochi|。",
    "火车:huoche|九点:jiudian|到:dao|站:zhan|。",
    "繁體字:fantizi|和:he|简体字:jiantizi|不同:butong|。",
    "孩子们:haizimen|在:zai|公园:gongyuan|玩:wan|。",
    "请:qing|给:gei|我:wo|一杯:yibei|茶:cha|。",
    "他:ta|说:shuo|“|你好:nihao|”|。",
    "北京:beijing|是:shi|中国:zhongguo|的:de|首都:shoudu|。",
    "我:wo|爱:ai|你:ni|。",
    "电脑:diannao|坏:huai|了:le|，|明天:mingtian|修:xiu|。",
    "今年:jinnian|冬天:dongtian|很:hen|冷:leng|。",
];

const KOREAN: [&str; 20] = [
    "안녕하세요.",
    "오늘 날씨가 좋네요.",
    "저는 서울에 살아요.",
    "한국어를 공부하고 있어요.",
    "커피 한 잔 주세요.",
    "내일 회의는 세 시에 있어요.",
    "고양이가 창밖을 봐요.",
    "도서관에서 책을 빌렸어요.",
    "감사합니다, 또 만나요!",
    "비가 와서 우산을 가져가요.",
    "이 문제는 어려워요.",
    "기차가 아홉 시에 도착해요.",
    "우리는 내일 부산에 가요.",
    "김치찌개가 정말 맛있어요.",
    "친구와 함께 영화를 봤어요.",
    "소프트웨어를 개발하고 있어요.",
    "학교에 걸어서 가요.",
    "꽃이 예쁘게 피었어요.",
    "지금 몇 시예요?",
    "좋은 아침입니다, 김 선생님.",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twenty_sentences_each() {
        assert_eq!(turkish().len(), 20);
        assert_eq!(japanese().len(), 20);
        assert_eq!(chinese().len(), 20);
        assert_eq!(korean().len(), 20);
        // Every Korean letter is a precomposed syllable (each one's keys are known).
        for s in korean() {
            for c in s.text.chars() {
                assert!(
                    ('\u{AC00}'..='\u{D7A3}').contains(&c) || c.is_ascii(),
                    "{c:?} in {}",
                    s.text
                );
            }
        }
    }

    #[test]
    fn text_is_the_concatenated_surfaces() {
        let s = &japanese()[0];
        assert_eq!(s.text, "今日はいい天気ですね。");
        assert_eq!(s.segments[0].reading, "きょう");
        assert_eq!(s.segments[1].reading, "は");
        assert_eq!(chinese()[0].text, "你好，世界。");
    }

    #[test]
    fn turkish_set_covers_every_special_letter() {
        let all: String = turkish().iter().map(|s| s.text.as_str()).collect();
        for c in "çğıöşüÇĞİÖŞÜ".chars() {
            assert!(all.contains(c), "missing {c}");
        }
        // The dotted/dotless pair in both cases.
        assert!(all.contains('I') && all.contains('i'));
        // The apostrophe the sentences use must survive the segment parser.
        assert!(turkish()[0].text.contains('\''));
    }

    #[test]
    fn japanese_and_chinese_cover_the_awkward_cases() {
        let ja: String = japanese().iter().map(|s| s.text.as_str()).collect();
        assert!(ja.contains('𠮷'), "a character outside the BMP");
        assert!(ja.contains('ー') && ja.contains('ェ') && ja.contains('「') && ja.contains('Ａ'));
        let zh: String = chinese().iter().map(|s| s.text.as_str()).collect();
        assert!(zh.contains('體') && zh.contains('“') && zh.contains('？'));
    }

    #[test]
    fn every_segment_has_a_reading() {
        for s in japanese().iter().chain(chinese().iter()) {
            for seg in &s.segments {
                assert!(!seg.surface.is_empty() && !seg.reading.is_empty());
            }
        }
    }

    #[test]
    fn the_web_island_page_has_the_same_sentences() {
        let html = include_str!("../manual/typing-test.html");
        for s in turkish()
            .iter()
            .chain(japanese().iter())
            .chain(chinese().iter())
        {
            assert!(
                html.contains(&s.text),
                "typing-test.html is missing: {}",
                s.text
            );
        }
    }
}
