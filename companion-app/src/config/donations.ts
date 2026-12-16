export interface DonationConfig {
  projectName: string;
  developerName: string;
  developerPhone: string;
  originBadge: string;
  githubSponsorsUrl: string;
  buyMeACoffeeUrl: string;
  kofiUrl: string;
  razorpayUrl: string;
  paypalUrl: string;
  upi: {
    id: string;
    payeeName: string;
    note: string;
    qrImageUrl?: string;
  };
}

/**
 * Single source of truth for OS-Bridge developer info & support/gift links.
 */
export const DONATION_CONFIG: DonationConfig = {
  projectName: "OS-Bridge",
  developerName: "Kadiyala Manoj",
  developerPhone: "9346793364",
  originBadge: "Made with ❤️ from India",
  githubSponsorsUrl: "https://github.com/sponsors/YOUR_USERNAME",
  buyMeACoffeeUrl: "https://buymeacoffee.com/YOUR_USERNAME",
  kofiUrl: "https://ko-fi.com/YOUR_USERNAME",
  razorpayUrl: "https://razorpay.me/@YOUR_HANDLE",
  paypalUrl: "https://paypal.me/YOUR_USERNAME",
  upi: {
    id: "9346793364@upi",
    payeeName: "Kadiyala Manoj",
    note: "Support OS-Bridge Open Source",
    qrImageUrl: "",
  },
};
