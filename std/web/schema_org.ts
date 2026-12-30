// The types of Schema.org that `jsonLd` takes (068): those of articles, products, organizations, breadcrumbs, questions and
// events, with the ones that they refer to.

/** A date, or a date and a time, in ISO 8601. */
type SchemaDate = string | Date;

/** Another thing by its `@id`. */
interface Reference {
  readonly "@id": string;
}

interface Thing {
  readonly "@id"?: string;
  readonly name?: string;
  readonly description?: string;
  readonly url?: string;
  readonly image?: string | ImageObject | readonly string[] | readonly ImageObject[];
  /** Pages that say without doubt which thing it is, such as its profile in a social network. */
  readonly sameAs?: string | readonly string[];
}

interface ImageObject {
  readonly "@type": "ImageObject";
  readonly url: string;
  readonly width?: number;
  readonly height?: number;
  readonly caption?: string;
}

interface Person extends Thing {
  readonly "@type": "Person";
  readonly name: string;
  readonly jobTitle?: string;
  readonly email?: string;
}

interface PostalAddress {
  readonly "@type": "PostalAddress";
  readonly streetAddress?: string;
  readonly addressLocality?: string;
  readonly addressRegion?: string;
  readonly postalCode?: string;
  /** The code of the country in ISO 3166-1, of two letters. */
  readonly addressCountry?: string;
}

interface ContactPoint {
  readonly "@type": "ContactPoint";
  readonly telephone?: string;
  readonly email?: string;
  readonly contactType?: string;
  readonly areaServed?: string | readonly string[];
  readonly availableLanguage?: string | readonly string[];
}

interface Organization extends Thing {
  readonly "@type":
    | "Organization"
    | "Corporation"
    | "LocalBusiness"
    | "NewsMediaOrganization"
    | "OnlineStore";
  readonly name: string;
  readonly legalName?: string;
  readonly logo?: string | ImageObject;
  readonly email?: string;
  readonly telephone?: string;
  readonly address?: string | PostalAddress;
  readonly contactPoint?: ContactPoint | readonly ContactPoint[];
  readonly foundingDate?: SchemaDate;
  readonly vatID?: string;
}

/** Who writes, publishes or organizes something. */
type Agent = Person | Organization | Reference;

interface Article extends Thing {
  readonly "@type": "Article" | "BlogPosting" | "NewsArticle" | "TechArticle";
  readonly headline: string;
  readonly author?: Agent | readonly Agent[];
  readonly publisher?: Agent;
  readonly datePublished?: SchemaDate;
  readonly dateModified?: SchemaDate;
  readonly articleSection?: string;
  readonly articleBody?: string;
  readonly keywords?: string | readonly string[];
  readonly inLanguage?: string;
  /** The address of the page that is about it. */
  readonly mainEntityOfPage?: string;
}

interface Brand {
  readonly "@type": "Brand";
  readonly name: string;
}

/** A state of the stock, as its address in Schema.org. */
type Availability =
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

interface Offer {
  readonly "@type": "Offer";
  readonly price: number | string;
  /** The code of the currency in ISO 4217. */
  readonly priceCurrency: string;
  readonly availability?: Availability;
  readonly priceValidUntil?: SchemaDate;
  readonly validFrom?: SchemaDate;
  readonly url?: string;
  readonly seller?: Agent;
}

interface AggregateOffer {
  readonly "@type": "AggregateOffer";
  readonly lowPrice: number | string;
  readonly highPrice?: number | string;
  readonly priceCurrency: string;
  readonly offerCount?: number;
}

interface Rating {
  readonly "@type": "Rating";
  readonly ratingValue: number;
  readonly bestRating?: number;
  readonly worstRating?: number;
}

interface AggregateRating {
  readonly "@type": "AggregateRating";
  readonly ratingValue: number;
  readonly ratingCount?: number;
  readonly reviewCount?: number;
  readonly bestRating?: number;
  readonly worstRating?: number;
}

interface Review {
  readonly "@type": "Review";
  readonly author: Agent;
  readonly reviewRating?: Rating;
  readonly reviewBody?: string;
  readonly datePublished?: SchemaDate;
}

interface Product extends Thing {
  readonly "@type": "Product";
  readonly name: string;
  readonly sku?: string;
  readonly gtin?: string;
  readonly mpn?: string;
  readonly brand?: Brand | Organization;
  readonly category?: string;
  readonly offers?: Offer | AggregateOffer | readonly Offer[];
  readonly aggregateRating?: AggregateRating;
  readonly review?: Review | readonly Review[];
}

interface ListItem {
  readonly "@type": "ListItem";
  /** Its place, from 1. */
  readonly position: number;
  readonly name: string;
  /** Its address, which the last one may leave out. */
  readonly item?: string;
}

interface BreadcrumbList {
  readonly "@type": "BreadcrumbList";
  readonly itemListElement: readonly ListItem[];
}

interface Answer {
  readonly "@type": "Answer";
  readonly text: string;
}

interface Question {
  readonly "@type": "Question";
  readonly name: string;
  readonly acceptedAnswer: Answer;
}

interface FAQPage extends Thing {
  readonly "@type": "FAQPage";
  readonly mainEntity: readonly Question[];
}

interface Place {
  readonly "@type": "Place";
  readonly name?: string;
  readonly address: string | PostalAddress;
}

interface VirtualLocation {
  readonly "@type": "VirtualLocation";
  readonly url: string;
}

interface Event extends Thing {
  readonly "@type":
    | "Event"
    | "BusinessEvent"
    | "EducationEvent"
    | "Festival"
    | "MusicEvent"
    | "SportsEvent"
    | "TheaterEvent";
  readonly name: string;
  readonly startDate: SchemaDate;
  readonly endDate?: SchemaDate;
  readonly location: Place | VirtualLocation | readonly (Place | VirtualLocation)[];
  readonly eventStatus?:
    | "https://schema.org/EventCancelled"
    | "https://schema.org/EventMovedOnline"
    | "https://schema.org/EventPostponed"
    | "https://schema.org/EventRescheduled"
    | "https://schema.org/EventScheduled";
  readonly eventAttendanceMode?:
    | "https://schema.org/MixedEventAttendanceMode"
    | "https://schema.org/OfflineEventAttendanceMode"
    | "https://schema.org/OnlineEventAttendanceMode";
  readonly offers?: Offer | readonly Offer[];
  readonly organizer?: Agent;
  readonly performer?: Agent | readonly Agent[];
}

/** One of the things that a page can describe. */
type SchemaOrgNode = Article | BreadcrumbList | Event | FAQPage | Organization | Person | Product;

interface InContext {
  readonly "@context": "https://schema.org";
}

/** Several things that refer to each other by their `@id`. */
interface SchemaOrgGraph extends InContext {
  readonly "@graph": readonly SchemaOrgNode[];
}

/** What `jsonLd` takes: a thing, or several, in the context of Schema.org. */
export type SchemaOrgThing = (SchemaOrgNode & InContext) | SchemaOrgGraph;
