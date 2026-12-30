// The types of `twitter.json`, the answer of a search with 100 messages.

interface Metadata {
  result_type: string;
  iso_language_code: string;
}

interface Url {
  url: string;
  expanded_url: string;
  display_url: string;
  indices: number[];
}

interface UrlEntities {
  urls: Url[];
}

interface UserEntities {
  description: UrlEntities;
  url?: UrlEntities;
}

interface User {
  id: i64;
  id_str: string;
  name: string;
  screen_name: string;
  location: string;
  description: string;
  url: string | null;
  entities: UserEntities;
  protected: boolean;
  followers_count: number;
  friends_count: number;
  listed_count: number;
  created_at: string;
  favourites_count: number;
  utc_offset: number | null;
  time_zone: string | null;
  geo_enabled: boolean;
  verified: boolean;
  statuses_count: number;
  lang: string;
  contributors_enabled: boolean;
  is_translator: boolean;
  is_translation_enabled: boolean;
  profile_background_color: string;
  profile_background_image_url: string;
  profile_background_image_url_https: string;
  profile_background_tile: boolean;
  profile_image_url: string;
  profile_image_url_https: string;
  profile_banner_url?: string;
  profile_link_color: string;
  profile_sidebar_border_color: string;
  profile_sidebar_fill_color: string;
  profile_text_color: string;
  profile_use_background_image: boolean;
  default_profile: boolean;
  default_profile_image: boolean;
  following: boolean;
  follow_request_sent: boolean;
  notifications: boolean;
}

interface Hashtag {
  text: string;
  indices: number[];
}

interface UserMention {
  screen_name: string;
  name: string;
  id: i64;
  id_str: string;
  indices: number[];
}

interface Size {
  w: number;
  h: number;
  resize: string;
}

interface Sizes {
  medium: Size;
  small: Size;
  thumb: Size;
  large: Size;
}

interface Media {
  id: i64;
  id_str: string;
  indices: number[];
  media_url: string;
  media_url_https: string;
  url: string;
  display_url: string;
  expanded_url: string;
  type: string;
  sizes: Sizes;
  source_status_id?: i64;
  source_status_id_str?: string;
}

interface Entities {
  hashtags: Hashtag[];
  symbols: string[];
  urls: Url[];
  user_mentions: UserMention[];
  media?: Media[];
}

interface Status {
  metadata: Metadata;
  created_at: string;
  id: i64;
  id_str: string;
  text: string;
  source: string;
  truncated: boolean;
  in_reply_to_status_id: i64 | null;
  in_reply_to_status_id_str: string | null;
  in_reply_to_user_id: i64 | null;
  in_reply_to_user_id_str: string | null;
  in_reply_to_screen_name: string | null;
  user: User;
  geo: null;
  coordinates: null;
  place: null;
  contributors: null;
  retweet_count: number;
  favorite_count: number;
  entities: Entities;
  favorited: boolean;
  retweeted: boolean;
  lang: string;
  retweeted_status?: Status;
  possibly_sensitive?: boolean;
}

interface SearchMetadata {
  completed_in: number;
  max_id: i64;
  max_id_str: string;
  next_results: string;
  query: string;
  refresh_url: string;
  count: number;
  since_id: i64;
  since_id_str: string;
}

export interface Answer {
  statuses: Status[];
  search_metadata: SearchMetadata;
}
