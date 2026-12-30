// The types of Schema.org that search engines read most (068 `jsonLd`), with the names of its vocabulary.

/** A date as ISO 8601 writes it. */
type DateText = string;

/** What every thing has. */
interface Thing {
  "@id"?: string;
  name?: string;
  description?: string;
  url?: string;
  image?: string | string[] | ImageObject | ImageObject[];
  /** Pages of other sites about the same thing. */
  sameAs?: string | string[];
}

interface ImageObject extends Thing {
  "@type": "ImageObject";
  contentUrl?: string;
  caption?: string;
}

interface PostalAddress extends Thing {
  "@type": "PostalAddress";
  streetAddress?: string;
  addressLocality?: string;
  addressRegion?: string;
  postalCode?: string;
  addressCountry?: string;
}

interface ContactPoint extends Thing {
  "@type": "ContactPoint";
  contactType?: string;
  email?: string;
  telephone?: string;
  areaServed?: string;
  availableLanguage?: string;
}

interface Person extends Thing {
  "@type": "Person";
  email?: string;
  jobTitle?: string;
  worksFor?: Organization;
}

interface Organization extends Thing {
  "@type": "Organization";
  legalName?: string;
  logo?: string | ImageObject;
  email?: string;
  telephone?: string;
  address?: string | PostalAddress;
  contactPoint?: ContactPoint | ContactPoint[];
  foundingDate?: DateText;
  taxID?: string;
  vatID?: string;
}

interface Brand extends Thing {
  "@type": "Brand";
  logo?: string | ImageObject;
}

interface Rating extends Thing {
  "@type": "Rating";
  ratingValue: number;
  bestRating?: number;
  worstRating?: number;
}

interface AggregateRating extends Thing {
  "@type": "AggregateRating";
  ratingValue: number;
  bestRating?: number;
  worstRating?: number;
  ratingCount?: number;
  reviewCount?: number;
}

interface Review extends Thing {
  "@type": "Review";
  author?: Person | Organization;
  datePublished?: DateText;
  reviewBody?: string;
  reviewRating?: Rating;
}

interface Offer extends Thing {
  "@type": "Offer";
  price?: number | string;
  priceCurrency?: string;
  priceValidUntil?: DateText;
  validFrom?: DateText;
  availability?:
    | "https://schema.org/BackOrder"
    | "https://schema.org/Discontinued"
    | "https://schema.org/InStock"
    | "https://schema.org/InStoreOnly"
    | "https://schema.org/LimitedAvailability"
    | "https://schema.org/OnlineOnly"
    | "https://schema.org/OutOfStock"
    | "https://schema.org/PreOrder"
    | "https://schema.org/PreSale"
    | "https://schema.org/SoldOut";
  itemCondition?:
    | "https://schema.org/DamagedCondition"
    | "https://schema.org/NewCondition"
    | "https://schema.org/RefurbishedCondition"
    | "https://schema.org/UsedCondition";
  seller?: Person | Organization;
}

interface Article extends Thing {
  "@type": "Article" | "BlogPosting" | "NewsArticle" | "TechArticle";
  headline: string;
  author?: Person | Organization | (Person | Organization)[];
  publisher?: Person | Organization;
  datePublished?: DateText;
  dateModified?: DateText;
  articleSection?: string;
  articleBody?: string;
  wordCount?: number;
  keywords?: string;
  inLanguage?: string;
  /** The page that the article is the main thing of. */
  mainEntityOfPage?: string;
}

interface Product extends Thing {
  "@type": "Product";
  name: string;
  sku?: string;
  gtin?: string;
  mpn?: string;
  brand?: Brand | Organization;
  category?: string;
  color?: string;
  material?: string;
  offers?: Offer | Offer[];
  aggregateRating?: AggregateRating;
  review?: Review | Review[];
}

interface ListItem extends Thing {
  "@type": "ListItem";
  position: number;
  /** The address of the item. The last one of a path has none, for it is the page itself. */
  item?: string;
}

interface BreadcrumbList extends Thing {
  "@type": "BreadcrumbList";
  itemListElement: ListItem[];
}

interface Answer extends Thing {
  "@type": "Answer";
  text: string;
}

interface Question extends Thing {
  "@type": "Question";
  name: string;
  acceptedAnswer: Answer;
}

interface FAQPage extends Thing {
  "@type": "FAQPage";
  mainEntity: Question[];
}

interface Place extends Thing {
  "@type": "Place";
  address?: string | PostalAddress;
  telephone?: string;
}

interface VirtualLocation extends Thing {
  "@type": "VirtualLocation";
  url: string;
}

interface Event extends Thing {
  "@type": "Event";
  name: string;
  startDate: DateText;
  endDate?: DateText;
  eventStatus?:
    | "https://schema.org/EventCancelled"
    | "https://schema.org/EventMovedOnline"
    | "https://schema.org/EventPostponed"
    | "https://schema.org/EventRescheduled"
    | "https://schema.org/EventScheduled";
  eventAttendanceMode?:
    | "https://schema.org/MixedEventAttendanceMode"
    | "https://schema.org/OfflineEventAttendanceMode"
    | "https://schema.org/OnlineEventAttendanceMode";
  location?: Place | VirtualLocation | (Place | VirtualLocation)[];
  organizer?: Person | Organization;
  performer?: Person | Organization;
  offers?: Offer | Offer[];
}

/** What a page may say that it is about. */
export type SchemaOrgThing = { "@context": "https://schema.org" } & (
    | Article
    | BreadcrumbList
    | Event
    | FAQPage
    | Organization
    | Product);
